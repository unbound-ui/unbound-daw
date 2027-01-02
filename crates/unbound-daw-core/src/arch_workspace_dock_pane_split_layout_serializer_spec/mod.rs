use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const FORMAT_HEADER: &str = "DOCK_LAYOUT_V1";
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;
const MIN_RATIO_BP_LIMIT: u16 = 1;
const MAX_RATIO_BP_LIMIT: u16 = 9999;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PaneId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct FloatingWindowId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LayoutVersion {
    pub major: u16,
    pub minor: u16,
}

impl LayoutVersion {
    pub fn current() -> Self {
        Self { major: 1, minor: 0 }
    }

    pub fn is_compatible_with(self, reader: Self) -> bool {
        self.major == reader.major
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PanelKind {
    Arrangement,
    Mixer,
    PianoRoll,
    Browser,
    Inspector,
    AudioEditor,
    Automation,
    Console,
    PluginRack,
    VideoPreview,
    SpectrumAnalyzer,
    Custom,
}

impl PanelKind {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Arrangement => "arrangement",
            Self::Mixer => "mixer",
            Self::PianoRoll => "piano_roll",
            Self::Browser => "browser",
            Self::Inspector => "inspector",
            Self::AudioEditor => "audio_editor",
            Self::Automation => "automation",
            Self::Console => "console",
            Self::PluginRack => "plugin_rack",
            Self::VideoPreview => "video_preview",
            Self::SpectrumAnalyzer => "spectrum_analyzer",
            Self::Custom => "custom",
        }
    }

    pub fn parse_token(token: &str) -> Result<Self, DockLayoutError> {
        match token {
            "arrangement" => Ok(Self::Arrangement),
            "mixer" => Ok(Self::Mixer),
            "piano_roll" => Ok(Self::PianoRoll),
            "browser" => Ok(Self::Browser),
            "inspector" => Ok(Self::Inspector),
            "audio_editor" => Ok(Self::AudioEditor),
            "automation" => Ok(Self::Automation),
            "console" => Ok(Self::Console),
            "plugin_rack" => Ok(Self::PluginRack),
            "video_preview" => Ok(Self::VideoPreview),
            "spectrum_analyzer" => Ok(Self::SpectrumAnalyzer),
            "custom" => Ok(Self::Custom),
            _ => Err(DockLayoutError::InvalidField {
                field: "面板类型".to_string(),
                detail: format!("未知的面板类型标识：{}", token),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DockSlotSide {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Floating,
}

impl DockSlotSide {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Center => "center",
            Self::Floating => "floating",
        }
    }

    pub fn parse_token(token: &str) -> Result<Self, DockLayoutError> {
        match token {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "center" => Ok(Self::Center),
            "floating" => Ok(Self::Floating),
            _ => Err(DockLayoutError::InvalidField {
                field: "停靠方位".to_string(),
                detail: format!("未知的停靠方位标识：{}", token),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

impl SplitAxis {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
        }
    }

    pub fn parse_token(token: &str) -> Result<Self, DockLayoutError> {
        match token {
            "horizontal" => Ok(Self::Horizontal),
            "vertical" => Ok(Self::Vertical),
            _ => Err(DockLayoutError::InvalidField {
                field: "分屏方向".to_string(),
                detail: format!("未知的分屏方向标识：{}", token),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TabBarPosition {
    Top,
    Bottom,
}

impl TabBarPosition {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    pub fn parse_token(token: &str) -> Result<Self, DockLayoutError> {
        match token {
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            _ => Err(DockLayoutError::InvalidField {
                field: "标签栏位置".to_string(),
                detail: format!("未知的标签栏位置标识：{}", token),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaneDescriptor {
    pub id: PaneId,
    pub kind: PanelKind,
    pub title: String,
    pub visible: bool,
    pub pinned: bool,
    pub closable: bool,
    pub min_width_px: u32,
    pub min_height_px: u32,
    pub max_width_px: u32,
    pub max_height_px: u32,
    pub scroll_x: i32,
    pub scroll_y: i32,
    pub zoom_permille: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TabGroupNode {
    pub id: NodeId,
    pub tabs: Vec<PaneId>,
    pub active_tab_index: usize,
    pub collapsed: bool,
    pub tab_bar_position: TabBarPosition,
    pub lock_order: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SplitNode {
    pub id: NodeId,
    pub axis: SplitAxis,
    pub ratio_bp: u16,
    pub divider_locked: bool,
    pub first: Box<LayoutNode>,
    pub second: Box<LayoutNode>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LayoutNode {
    TabGroup(TabGroupNode),
    Split(SplitNode),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FloatingWindowSpec {
    pub id: FloatingWindowId,
    pub title: String,
    pub root: LayoutNode,
    pub rect: WindowRect,
    pub display_id: u32,
    pub always_on_top: bool,
    pub opacity_permille: u16,
    pub minimized: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DockLayoutDocument {
    pub version: LayoutVersion,
    pub name: String,
    pub root: LayoutNode,
    pub panes: BTreeMap<PaneId, PaneDescriptor>,
    pub floating_windows: Vec<FloatingWindowSpec>,
    pub dock_pins: BTreeMap<DockSlotSide, PaneId>,
    pub active_pane: Option<PaneId>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutPolicy {
    pub max_tree_depth: usize,
    pub max_pane_count: usize,
    pub max_floating_windows: usize,
    pub min_split_ratio_bp: u16,
    pub max_split_ratio_bp: u16,
    pub min_pane_px: u32,
    pub max_title_len: usize,
    pub max_metadata_entries: usize,
}

impl LayoutPolicy {
    pub fn standard() -> Self {
        Self {
            max_tree_depth: 16,
            max_pane_count: 128,
            max_floating_windows: 16,
            min_split_ratio_bp: 500,
            max_split_ratio_bp: 9500,
            min_pane_px: 40,
            max_title_len: 128,
            max_metadata_entries: 64,
        }
    }

    pub fn validate_self(&self) -> Result<(), DockLayoutError> {
        if self.max_tree_depth == 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "最大树深度必须大于零".to_string(),
            ));
        }
        if self.max_pane_count == 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "最大面板数量必须大于零".to_string(),
            ));
        }
        if self.min_split_ratio_bp < MIN_RATIO_BP_LIMIT
            || self.max_split_ratio_bp > MAX_RATIO_BP_LIMIT
            || self.min_split_ratio_bp >= self.max_split_ratio_bp
        {
            return Err(DockLayoutError::InvalidPolicy(
                "分屏比例上下限超出有效范围或下限不小于上限".to_string(),
            ));
        }
        if self.max_title_len == 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "标题最大长度必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutMetrics {
    pub node_count: usize,
    pub split_count: usize,
    pub tab_group_count: usize,
    pub pane_count: usize,
    pub floating_count: usize,
    pub max_depth: usize,
    pub visible_pane_count: usize,
    pub pinned_pane_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutDiff {
    pub added_panes: BTreeSet<PaneId>,
    pub removed_panes: BTreeSet<PaneId>,
    pub modified_panes: BTreeSet<PaneId>,
    pub changed_splits: BTreeSet<NodeId>,
    pub root_changed: bool,
    pub floating_changed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryReason {
    CorruptedFormat,
    ChecksumMismatch,
    IncompatibleVersion,
    ValidationFailed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryOutcome {
    pub document: DockLayoutDocument,
    pub used_fallback: bool,
    pub reason: Option<RecoveryReason>,
    pub diagnostic: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DockLayoutError {
    InvalidPolicy(String),
    InvalidField {
        field: String,
        detail: String,
    },
    DuplicateNodeId(NodeId),
    DuplicatePaneId(PaneId),
    DuplicateFloatingWindowId(FloatingWindowId),
    DanglingPaneReference(PaneId),
    UnplacedPane(PaneId),
    EmptyTabGroup(NodeId),
    InvalidActiveTabIndex {
        group_id: NodeId,
        index: usize,
        len: usize,
    },
    SplitRatioOutOfBounds {
        split_id: NodeId,
        ratio_bp: u16,
    },
    TreeDepthExceeded {
        depth: usize,
        limit: usize,
    },
    PaneLimitExceeded {
        count: usize,
        limit: usize,
    },
    FloatingLimitExceeded {
        count: usize,
        limit: usize,
    },
    MetadataLimitExceeded {
        count: usize,
        limit: usize,
    },
    NodeNotFound(NodeId),
    PaneNotFound(PaneId),
    FloatingWindowNotFound(FloatingWindowId),
    InvalidWindowSize(String),
    InvalidHeader(String),
    IncompatibleVersion {
        found: LayoutVersion,
        current: LayoutVersion,
    },
    ChecksumMismatch {
        computed: u64,
        stored: u64,
    },
    MalformedRecord {
        line: usize,
        detail: String,
    },
    MissingSection(String),
}

impl fmt::Display for DockLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "布局策略无效：{}", msg),
            Self::InvalidField { field, detail } => write!(f, "字段 {} 无效：{}", field, detail),
            Self::DuplicateNodeId(id) => write!(f, "检测到重复的节点标识：{}", id.0),
            Self::DuplicatePaneId(id) => write!(f, "检测到重复挂载的面板标识：{}", id.0),
            Self::DuplicateFloatingWindowId(id) => {
                write!(f, "检测到重复的浮动窗口标识：{}", id.0)
            }
            Self::DanglingPaneReference(id) => write!(f, "检测到未定义的面板引用：{}", id.0),
            Self::UnplacedPane(id) => write!(f, "存在未挂载到布局树的孤立面板：{}", id.0),
            Self::EmptyTabGroup(id) => write!(f, "标签页组不能为空：{}", id.0),
            Self::InvalidActiveTabIndex {
                group_id,
                index,
                len,
            } => write!(
                f,
                "标签页组 {} 的激活索引 {} 越界（总数 {}）",
                group_id.0, index, len
            ),
            Self::SplitRatioOutOfBounds { split_id, ratio_bp } => {
                write!(
                    f,
                    "分屏节点 {} 的比例 {} 基点超出策略范围",
                    split_id.0, ratio_bp
                )
            }
            Self::TreeDepthExceeded { depth, limit } => {
                write!(f, "布局树深度 {} 超过上限 {}", depth, limit)
            }
            Self::PaneLimitExceeded { count, limit } => {
                write!(f, "面板总数 {} 超过上限 {}", count, limit)
            }
            Self::FloatingLimitExceeded { count, limit } => {
                write!(f, "浮动窗口总数 {} 超过上限 {}", count, limit)
            }
            Self::MetadataLimitExceeded { count, limit } => {
                write!(f, "元数据条目数 {} 超过上限 {}", count, limit)
            }
            Self::NodeNotFound(id) => write!(f, "未找到指定的布局节点：{}", id.0),
            Self::PaneNotFound(id) => write!(f, "未找到指定的面板：{}", id.0),
            Self::FloatingWindowNotFound(id) => write!(f, "未找到指定的浮动窗口：{}", id.0),
            Self::InvalidWindowSize(msg) => write!(f, "窗口尺寸无效：{}", msg),
            Self::InvalidHeader(msg) => write!(f, "布局格式头无效：{}", msg),
            Self::IncompatibleVersion { found, current } => write!(
                f,
                "布局版本不兼容：文件版本 {}.{}，当前支持版本 {}.{}",
                found.major, found.minor, current.major, current.minor
            ),
            Self::ChecksumMismatch { computed, stored } => write!(
                f,
                "布局校验和不匹配：计算值 {:016x}，记录值 {:016x}",
                computed, stored
            ),
            Self::MalformedRecord { line, detail } => {
                write!(f, "第 {} 行记录格式错误：{}", line, detail)
            }
            Self::MissingSection(name) => write!(f, "缺少必需的数据段：{}", name),
        }
    }
}

impl std::error::Error for DockLayoutError {}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn escape_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_text(input: &str, line: usize) -> Result<String, DockLayoutError> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars
                .next()
                .ok_or_else(|| DockLayoutError::MalformedRecord {
                    line,
                    detail: "转义符位于行尾".to_string(),
                })?;
            match next {
                '\\' => out.push('\\'),
                'p' => out.push('|'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                _ => {
                    return Err(DockLayoutError::MalformedRecord {
                        line,
                        detail: format!("未知的转义序列：\\{}", next),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn split_fields(line: &str) -> Vec<&str> {
    line.split('|').collect()
}

fn parse_u64_field(token: &str, line: usize, label: &str) -> Result<u64, DockLayoutError> {
    token
        .parse::<u64>()
        .map_err(|_| DockLayoutError::MalformedRecord {
            line,
            detail: format!("无法将 {} 解析为无符号整数：{}", label, token),
        })
}

fn parse_u32_field(token: &str, line: usize, label: &str) -> Result<u32, DockLayoutError> {
    token
        .parse::<u32>()
        .map_err(|_| DockLayoutError::MalformedRecord {
            line,
            detail: format!("无法将 {} 解析为 32 位无符号整数：{}", label, token),
        })
}

fn parse_u16_field(token: &str, line: usize, label: &str) -> Result<u16, DockLayoutError> {
    token
        .parse::<u16>()
        .map_err(|_| DockLayoutError::MalformedRecord {
            line,
            detail: format!("无法将 {} 解析为 16 位无符号整数：{}", label, token),
        })
}

fn parse_i32_field(token: &str, line: usize, label: &str) -> Result<i32, DockLayoutError> {
    token
        .parse::<i32>()
        .map_err(|_| DockLayoutError::MalformedRecord {
            line,
            detail: format!("无法将 {} 解析为 32 位有符号整数：{}", label, token),
        })
}

fn parse_usize_field(token: &str, line: usize, label: &str) -> Result<usize, DockLayoutError> {
    token
        .parse::<usize>()
        .map_err(|_| DockLayoutError::MalformedRecord {
            line,
            detail: format!("无法将 {} 解析为索引整数：{}", label, token),
        })
}

fn parse_bool_field(token: &str, line: usize, label: &str) -> Result<bool, DockLayoutError> {
    match token {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(DockLayoutError::MalformedRecord {
            line,
            detail: format!("布尔字段 {} 必须为 0 或 1：{}", label, token),
        }),
    }
}

struct WalkState<'a> {
    policy: &'a LayoutPolicy,
    panes: &'a BTreeMap<PaneId, PaneDescriptor>,
    seen_nodes: BTreeSet<NodeId>,
    placed_panes: BTreeSet<PaneId>,
    node_count: usize,
    split_count: usize,
    tab_group_count: usize,
    max_depth: usize,
}

fn validate_node(
    node: &LayoutNode,
    depth: usize,
    state: &mut WalkState<'_>,
) -> Result<(), DockLayoutError> {
    if depth > state.policy.max_tree_depth {
        return Err(DockLayoutError::TreeDepthExceeded {
            depth,
            limit: state.policy.max_tree_depth,
        });
    }
    if depth > state.max_depth {
        state.max_depth = depth;
    }
    state.node_count += 1;
    match node {
        LayoutNode::TabGroup(group) => {
            if !state.seen_nodes.insert(group.id) {
                return Err(DockLayoutError::DuplicateNodeId(group.id));
            }
            state.tab_group_count += 1;
            if group.tabs.is_empty() {
                return Err(DockLayoutError::EmptyTabGroup(group.id));
            }
            if group.active_tab_index >= group.tabs.len() {
                return Err(DockLayoutError::InvalidActiveTabIndex {
                    group_id: group.id,
                    index: group.active_tab_index,
                    len: group.tabs.len(),
                });
            }
            for pane_id in &group.tabs {
                if !state.panes.contains_key(pane_id) {
                    return Err(DockLayoutError::DanglingPaneReference(*pane_id));
                }
                if !state.placed_panes.insert(*pane_id) {
                    return Err(DockLayoutError::DuplicatePaneId(*pane_id));
                }
            }
            Ok(())
        }
        LayoutNode::Split(split) => {
            if !state.seen_nodes.insert(split.id) {
                return Err(DockLayoutError::DuplicateNodeId(split.id));
            }
            state.split_count += 1;
            if split.ratio_bp < state.policy.min_split_ratio_bp
                || split.ratio_bp > state.policy.max_split_ratio_bp
            {
                return Err(DockLayoutError::SplitRatioOutOfBounds {
                    split_id: split.id,
                    ratio_bp: split.ratio_bp,
                });
            }
            validate_node(&split.first, depth + 1, state)?;
            validate_node(&split.second, depth + 1, state)?;
            Ok(())
        }
    }
}

pub fn validate_layout(
    doc: &DockLayoutDocument,
    policy: &LayoutPolicy,
) -> Result<LayoutMetrics, DockLayoutError> {
    policy.validate_self()?;
    if doc.name.is_empty() || doc.name.chars().count() > policy.max_title_len {
        return Err(DockLayoutError::InvalidField {
            field: "布局名称".to_string(),
            detail: format!("长度必须位于 1 至 {} 字符之间", policy.max_title_len),
        });
    }
    if doc.panes.len() > policy.max_pane_count {
        return Err(DockLayoutError::PaneLimitExceeded {
            count: doc.panes.len(),
            limit: policy.max_pane_count,
        });
    }
    if doc.floating_windows.len() > policy.max_floating_windows {
        return Err(DockLayoutError::FloatingLimitExceeded {
            count: doc.floating_windows.len(),
            limit: policy.max_floating_windows,
        });
    }
    if doc.metadata.len() > policy.max_metadata_entries {
        return Err(DockLayoutError::MetadataLimitExceeded {
            count: doc.metadata.len(),
            limit: policy.max_metadata_entries,
        });
    }

    let mut visible_pane_count = 0usize;
    let mut pinned_pane_count = 0usize;
    for (key, desc) in &doc.panes {
        if *key != desc.id {
            return Err(DockLayoutError::InvalidField {
                field: "面板映射键".to_string(),
                detail: format!("键 {} 与描述符标识 {} 不一致", key.0, desc.id.0),
            });
        }
        if desc.title.is_empty() || desc.title.chars().count() > policy.max_title_len {
            return Err(DockLayoutError::InvalidField {
                field: "面板标题".to_string(),
                detail: format!(
                    "面板 {} 的标题长度必须位于 1 至 {} 字符之间",
                    desc.id.0, policy.max_title_len
                ),
            });
        }
        if desc.min_width_px < policy.min_pane_px || desc.min_height_px < policy.min_pane_px {
            return Err(DockLayoutError::InvalidField {
                field: "面板最小尺寸".to_string(),
                detail: format!(
                    "面板 {} 的最小宽高不能低于 {} 像素",
                    desc.id.0, policy.min_pane_px
                ),
            });
        }
        if desc.max_width_px != 0 && desc.max_width_px < desc.min_width_px {
            return Err(DockLayoutError::InvalidField {
                field: "面板最大宽度".to_string(),
                detail: format!("面板 {} 的最大宽度小于最小宽度", desc.id.0),
            });
        }
        if desc.max_height_px != 0 && desc.max_height_px < desc.min_height_px {
            return Err(DockLayoutError::InvalidField {
                field: "面板最大高度".to_string(),
                detail: format!("面板 {} 的最大高度小于最小高度", desc.id.0),
            });
        }
        if desc.zoom_permille == 0 || desc.zoom_permille > 8000 {
            return Err(DockLayoutError::InvalidField {
                field: "面板缩放比例".to_string(),
                detail: format!("面板 {} 的缩放千分比必须位于 1 至 8000 之间", desc.id.0),
            });
        }
        if desc.visible {
            visible_pane_count += 1;
        }
        if desc.pinned {
            pinned_pane_count += 1;
        }
    }

    let mut state = WalkState {
        policy,
        panes: &doc.panes,
        seen_nodes: BTreeSet::new(),
        placed_panes: BTreeSet::new(),
        node_count: 0,
        split_count: 0,
        tab_group_count: 0,
        max_depth: 0,
    };

    validate_node(&doc.root, 1, &mut state)?;

    let mut seen_floating = BTreeSet::new();
    for win in &doc.floating_windows {
        if !seen_floating.insert(win.id) {
            return Err(DockLayoutError::DuplicateFloatingWindowId(win.id));
        }
        if win.title.is_empty() || win.title.chars().count() > policy.max_title_len {
            return Err(DockLayoutError::InvalidField {
                field: "浮动窗口标题".to_string(),
                detail: format!(
                    "窗口 {} 的标题长度必须位于 1 至 {} 字符之间",
                    win.id.0, policy.max_title_len
                ),
            });
        }
        if win.rect.width < policy.min_pane_px || win.rect.height < policy.min_pane_px {
            return Err(DockLayoutError::InvalidWindowSize(format!(
                "浮动窗口 {} 尺寸 {}x{} 小于最小像素 {}",
                win.id.0, win.rect.width, win.rect.height, policy.min_pane_px
            )));
        }
        if win.opacity_permille == 0 || win.opacity_permille > 1000 {
            return Err(DockLayoutError::InvalidField {
                field: "浮动窗口不透明度".to_string(),
                detail: format!("窗口 {} 的不透明度千分比必须位于 1 至 1000 之间", win.id.0),
            });
        }
        validate_node(&win.root, 1, &mut state)?;
    }

    for pane_id in doc.panes.keys() {
        if !state.placed_panes.contains(pane_id) {
            return Err(DockLayoutError::UnplacedPane(*pane_id));
        }
    }

    for pane_id in doc.dock_pins.values() {
        if !doc.panes.contains_key(pane_id) {
            return Err(DockLayoutError::DanglingPaneReference(*pane_id));
        }
    }

    if let Some(active) = doc.active_pane
        && !doc.panes.contains_key(&active)
    {
        return Err(DockLayoutError::DanglingPaneReference(active));
    }

    Ok(LayoutMetrics {
        node_count: state.node_count,
        split_count: state.split_count,
        tab_group_count: state.tab_group_count,
        pane_count: doc.panes.len(),
        floating_count: doc.floating_windows.len(),
        max_depth: state.max_depth,
        visible_pane_count,
        pinned_pane_count,
    })
}

fn node_min_extent(
    node: &LayoutNode,
    axis: SplitAxis,
    panes: &BTreeMap<PaneId, PaneDescriptor>,
    divider_px: u32,
) -> u32 {
    match node {
        LayoutNode::TabGroup(group) => {
            let mut extent = 0u32;
            for pane_id in &group.tabs {
                if let Some(desc) = panes.get(pane_id) {
                    let val = match axis {
                        SplitAxis::Horizontal => desc.min_width_px,
                        SplitAxis::Vertical => desc.min_height_px,
                    };
                    if val > extent {
                        extent = val;
                    }
                }
            }
            extent
        }
        LayoutNode::Split(split) => {
            let first = node_min_extent(&split.first, axis, panes, divider_px);
            let second = node_min_extent(&split.second, axis, panes, divider_px);
            if split.axis == axis {
                first.saturating_add(second).saturating_add(divider_px)
            } else {
                first.max(second)
            }
        }
    }
}

fn solve_node_rects(
    node: &LayoutNode,
    rect: WindowRect,
    divider_px: u32,
    panes: &BTreeMap<PaneId, PaneDescriptor>,
    node_rects: &mut BTreeMap<NodeId, WindowRect>,
    pane_rects: &mut BTreeMap<PaneId, WindowRect>,
) {
    match node {
        LayoutNode::TabGroup(group) => {
            node_rects.insert(group.id, rect);
            if let Some(active_id) = group.tabs.get(group.active_tab_index) {
                if let Some(desc) = panes.get(active_id)
                    && desc.visible
                {
                    pane_rects.insert(*active_id, rect);
                }
            }
        }
        LayoutNode::Split(split) => {
            node_rects.insert(split.id, rect);
            let total = match split.axis {
                SplitAxis::Horizontal => rect.width,
                SplitAxis::Vertical => rect.height,
            };
            let usable = total.saturating_sub(divider_px);
            let mut first_size =
                ((usable as u64).saturating_mul(split.ratio_bp as u64) / 10000) as u32;
            let min_first = node_min_extent(&split.first, split.axis, panes, divider_px);
            let min_second = node_min_extent(&split.second, split.axis, panes, divider_px);
            if usable >= min_first.saturating_add(min_second) {
                if first_size < min_first {
                    first_size = min_first;
                }
                let max_first = usable.saturating_sub(min_second);
                if first_size > max_first {
                    first_size = max_first;
                }
            }
            let second_size = usable.saturating_sub(first_size);
            let (first_rect, second_rect) = match split.axis {
                SplitAxis::Horizontal => (
                    WindowRect {
                        x: rect.x,
                        y: rect.y,
                        width: first_size,
                        height: rect.height,
                    },
                    WindowRect {
                        x: rect
                            .x
                            .saturating_add(first_size.saturating_add(divider_px) as i32),
                        y: rect.y,
                        width: second_size,
                        height: rect.height,
                    },
                ),
                SplitAxis::Vertical => (
                    WindowRect {
                        x: rect.x,
                        y: rect.y,
                        width: rect.width,
                        height: first_size,
                    },
                    WindowRect {
                        x: rect.x,
                        y: rect
                            .y
                            .saturating_add(first_size.saturating_add(divider_px) as i32),
                        width: rect.width,
                        height: second_size,
                    },
                ),
            };
            solve_node_rects(
                &split.first,
                first_rect,
                divider_px,
                panes,
                node_rects,
                pane_rects,
            );
            solve_node_rects(
                &split.second,
                second_rect,
                divider_px,
                panes,
                node_rects,
                pane_rects,
            );
        }
    }
}

pub fn compute_layout_geometry(
    doc: &DockLayoutDocument,
    viewport: WindowRect,
    divider_px: u32,
    policy: &LayoutPolicy,
) -> Result<(BTreeMap<NodeId, WindowRect>, BTreeMap<PaneId, WindowRect>), DockLayoutError> {
    validate_layout(doc, policy)?;
    if viewport.width == 0 || viewport.height == 0 {
        return Err(DockLayoutError::InvalidWindowSize(
            "视口宽高必须大于零".to_string(),
        ));
    }
    let mut node_rects = BTreeMap::new();
    let mut pane_rects = BTreeMap::new();
    solve_node_rects(
        &doc.root,
        viewport,
        divider_px,
        &doc.panes,
        &mut node_rects,
        &mut pane_rects,
    );
    for win in &doc.floating_windows {
        if !win.minimized {
            solve_node_rects(
                &win.root,
                win.rect,
                divider_px,
                &doc.panes,
                &mut node_rects,
                &mut pane_rects,
            );
        }
    }
    Ok((node_rects, pane_rects))
}

fn serialize_node(node: &LayoutNode, prefix: &str, out: &mut String) {
    match node {
        LayoutNode::TabGroup(group) => {
            let mut tabs_str = String::new();
            for (idx, pane_id) in group.tabs.iter().enumerate() {
                if idx > 0 {
                    tabs_str.push(',');
                }
                tabs_str.push_str(&pane_id.0.to_string());
            }
            out.push_str(&format!(
                "{}GROUP|{}|{}|{}|{}|{}|{}\n",
                prefix,
                group.id.0,
                tabs_str,
                group.active_tab_index,
                if group.collapsed { 1 } else { 0 },
                group.tab_bar_position.as_token(),
                if group.lock_order { 1 } else { 0 }
            ));
        }
        LayoutNode::Split(split) => {
            out.push_str(&format!(
                "{}SPLIT|{}|{}|{}|{}\n",
                prefix,
                split.id.0,
                split.axis.as_token(),
                split.ratio_bp,
                if split.divider_locked { 1 } else { 0 }
            ));
            serialize_node(&split.first, prefix, out);
            serialize_node(&split.second, prefix, out);
        }
    }
}

pub fn serialize_layout(
    doc: &DockLayoutDocument,
    policy: &LayoutPolicy,
) -> Result<String, DockLayoutError> {
    validate_layout(doc, policy)?;
    let mut body = String::new();
    body.push_str(&format!("{}\n", FORMAT_HEADER));
    body.push_str(&format!(
        "VERSION|{}|{}\n",
        doc.version.major, doc.version.minor
    ));
    body.push_str(&format!("NAME|{}\n", escape_text(&doc.name)));
    match doc.active_pane {
        Some(id) => body.push_str(&format!("ACTIVE|{}\n", id.0)),
        None => body.push_str("ACTIVE|NONE\n"),
    }
    for desc in doc.panes.values() {
        body.push_str(&format!(
            "PANE|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            desc.id.0,
            desc.kind.as_token(),
            escape_text(&desc.title),
            if desc.visible { 1 } else { 0 },
            if desc.pinned { 1 } else { 0 },
            if desc.closable { 1 } else { 0 },
            desc.min_width_px,
            desc.min_height_px,
            desc.max_width_px,
            desc.max_height_px,
            desc.scroll_x,
            desc.scroll_y,
            desc.zoom_permille
        ));
    }
    for (side, pane_id) in &doc.dock_pins {
        body.push_str(&format!("PIN|{}|{}\n", side.as_token(), pane_id.0));
    }
    for (key, value) in &doc.metadata {
        body.push_str(&format!(
            "META|{}|{}\n",
            escape_text(key),
            escape_text(value)
        ));
    }
    serialize_node(&doc.root, "NODE|", &mut body);
    for win in &doc.floating_windows {
        body.push_str(&format!(
            "FLOAT|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            win.id.0,
            escape_text(&win.title),
            win.rect.x,
            win.rect.y,
            win.rect.width,
            win.rect.height,
            win.display_id,
            if win.always_on_top { 1 } else { 0 },
            win.opacity_permille,
            if win.minimized { 1 } else { 0 }
        ));
        serialize_node(&win.root, "FNODE|", &mut body);
    }
    let checksum = fnv1a_64_bytes(body.as_bytes());
    body.push_str(&format!("CHECKSUM|{:016x}\n", checksum));
    Ok(body)
}

struct NodeToken {
    line: usize,
    fields: Vec<String>,
}

fn parse_node_tokens(
    tokens: &[NodeToken],
    cursor: &mut usize,
) -> Result<LayoutNode, DockLayoutError> {
    let tok = tokens
        .get(*cursor)
        .ok_or_else(|| DockLayoutError::MissingSection("布局树节点序列意外结束".to_string()))?;
    *cursor += 1;
    let kind =
        tok.fields
            .first()
            .map(String::as_str)
            .ok_or_else(|| DockLayoutError::MalformedRecord {
                line: tok.line,
                detail: "节点记录为空".to_string(),
            })?;
    match kind {
        "GROUP" => {
            if tok.fields.len() != 7 {
                return Err(DockLayoutError::MalformedRecord {
                    line: tok.line,
                    detail: "GROUP 节点字段数量应为 7".to_string(),
                });
            }
            let id = NodeId(parse_u64_field(&tok.fields[1], tok.line, "节点标识")?);
            let mut tabs = Vec::new();
            if !tok.fields[2].is_empty() {
                for part in tok.fields[2].split(',') {
                    tabs.push(PaneId(parse_u64_field(part, tok.line, "标签页标识")?));
                }
            }
            let active_tab_index = parse_usize_field(&tok.fields[3], tok.line, "激活索引")?;
            let collapsed = parse_bool_field(&tok.fields[4], tok.line, "折叠状态")?;
            let tab_bar_position = TabBarPosition::parse_token(&tok.fields[5])?;
            let lock_order = parse_bool_field(&tok.fields[6], tok.line, "锁定顺序")?;
            Ok(LayoutNode::TabGroup(TabGroupNode {
                id,
                tabs,
                active_tab_index,
                collapsed,
                tab_bar_position,
                lock_order,
            }))
        }
        "SPLIT" => {
            if tok.fields.len() != 5 {
                return Err(DockLayoutError::MalformedRecord {
                    line: tok.line,
                    detail: "SPLIT 节点字段数量应为 5".to_string(),
                });
            }
            let id = NodeId(parse_u64_field(&tok.fields[1], tok.line, "分屏节点标识")?);
            let axis = SplitAxis::parse_token(&tok.fields[2])?;
            let ratio_bp = parse_u16_field(&tok.fields[3], tok.line, "分屏比例")?;
            let divider_locked = parse_bool_field(&tok.fields[4], tok.line, "锁定分割线")?;
            let first = parse_node_tokens(tokens, cursor)?;
            let second = parse_node_tokens(tokens, cursor)?;
            Ok(LayoutNode::Split(SplitNode {
                id,
                axis,
                ratio_bp,
                divider_locked,
                first: Box::new(first),
                second: Box::new(second),
            }))
        }
        other => Err(DockLayoutError::MalformedRecord {
            line: tok.line,
            detail: format!("未知的节点类型：{}", other),
        }),
    }
}

pub fn deserialize_layout(
    input: &str,
    policy: &LayoutPolicy,
) -> Result<DockLayoutDocument, DockLayoutError> {
    policy.validate_self()?;
    let mut lines: Vec<&str> = input.lines().collect();
    if lines.is_empty() {
        return Err(DockLayoutError::InvalidHeader("输入内容为空".to_string()));
    }
    let last_line = match lines.pop() {
        Some(line) => line,
        None => return Err(DockLayoutError::InvalidHeader("输入内容为空".to_string())),
    };
    let last_fields = split_fields(last_line);
    if last_fields.len() != 2 || last_fields[0] != "CHECKSUM" {
        return Err(DockLayoutError::MissingSection(
            "CHECKSUM 校验行".to_string(),
        ));
    }
    let stored =
        u64::from_str_radix(last_fields[1], 16).map_err(|_| DockLayoutError::MalformedRecord {
            line: lines.len() + 1,
            detail: format!("无效的十六进制校验和：{}", last_fields[1]),
        })?;
    let mut body = String::new();
    for line in &lines {
        body.push_str(line);
        body.push('\n');
    }
    let computed = fnv1a_64_bytes(body.as_bytes());
    if computed != stored {
        return Err(DockLayoutError::ChecksumMismatch { computed, stored });
    }
    if lines[0] != FORMAT_HEADER {
        return Err(DockLayoutError::InvalidHeader(format!(
            "未知的格式头：{}",
            lines[0]
        )));
    }

    let mut version: Option<LayoutVersion> = None;
    let mut name: Option<String> = None;
    let mut active_pane: Option<PaneId> = None;
    let mut panes = BTreeMap::new();
    let mut dock_pins = BTreeMap::new();
    let mut metadata = BTreeMap::new();
    let mut root_tokens: Vec<NodeToken> = Vec::new();
    let mut floating_headers: Vec<(FloatingWindowId, String, WindowRect, u32, bool, u16, bool)> =
        Vec::new();
    let mut floating_tokens: Vec<Vec<NodeToken>> = Vec::new();

    for (idx, line) in lines.iter().enumerate().skip(1) {
        let line_no = idx + 1;
        let fields = split_fields(line);
        if fields.is_empty() {
            continue;
        }
        match fields[0] {
            "VERSION" => {
                if fields.len() != 3 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "VERSION 字段数量应为 3".to_string(),
                    });
                }
                let ver = LayoutVersion {
                    major: parse_u16_field(fields[1], line_no, "主版本号")?,
                    minor: parse_u16_field(fields[2], line_no, "次版本号")?,
                };
                if !ver.is_compatible_with(LayoutVersion::current()) {
                    return Err(DockLayoutError::IncompatibleVersion {
                        found: ver,
                        current: LayoutVersion::current(),
                    });
                }
                version = Some(ver);
            }
            "NAME" => {
                if fields.len() != 2 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "NAME 字段数量应为 2".to_string(),
                    });
                }
                name = Some(unescape_text(fields[1], line_no)?);
            }
            "ACTIVE" => {
                if fields.len() != 2 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "ACTIVE 字段数量应为 2".to_string(),
                    });
                }
                if fields[1] == "NONE" {
                    active_pane = None;
                } else {
                    active_pane = Some(PaneId(parse_u64_field(fields[1], line_no, "激活面板")?));
                }
            }
            "PANE" => {
                if fields.len() != 14 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "PANE 字段数量应为 14".to_string(),
                    });
                }
                let id = PaneId(parse_u64_field(fields[1], line_no, "面板标识")?);
                let kind = PanelKind::parse_token(fields[2])?;
                let title = unescape_text(fields[3], line_no)?;
                let visible = parse_bool_field(fields[4], line_no, "可见状态")?;
                let pinned = parse_bool_field(fields[5], line_no, "固定状态")?;
                let closable = parse_bool_field(fields[6], line_no, "可关闭状态")?;
                let min_width_px = parse_u32_field(fields[7], line_no, "最小宽度")?;
                let min_height_px = parse_u32_field(fields[8], line_no, "最小高度")?;
                let max_width_px = parse_u32_field(fields[9], line_no, "最大宽度")?;
                let max_height_px = parse_u32_field(fields[10], line_no, "最大高度")?;
                let scroll_x = parse_i32_field(fields[11], line_no, "横向滚动")?;
                let scroll_y = parse_i32_field(fields[12], line_no, "纵向滚动")?;
                let zoom_permille = parse_u16_field(fields[13], line_no, "缩放比例")?;
                if panes.contains_key(&id) {
                    return Err(DockLayoutError::DuplicatePaneId(id));
                }
                panes.insert(
                    id,
                    PaneDescriptor {
                        id,
                        kind,
                        title,
                        visible,
                        pinned,
                        closable,
                        min_width_px,
                        min_height_px,
                        max_width_px,
                        max_height_px,
                        scroll_x,
                        scroll_y,
                        zoom_permille,
                    },
                );
            }
            "PIN" => {
                if fields.len() != 3 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "PIN 字段数量应为 3".to_string(),
                    });
                }
                let side = DockSlotSide::parse_token(fields[1])?;
                let pane_id = PaneId(parse_u64_field(fields[2], line_no, "停靠面板标识")?);
                dock_pins.insert(side, pane_id);
            }
            "META" => {
                if fields.len() != 3 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "META 字段数量应为 3".to_string(),
                    });
                }
                let key = unescape_text(fields[1], line_no)?;
                let value = unescape_text(fields[2], line_no)?;
                metadata.insert(key, value);
            }
            "NODE" => {
                let node_fields: Vec<String> =
                    fields[1..].iter().map(|s| (*s).to_string()).collect();
                root_tokens.push(NodeToken {
                    line: line_no,
                    fields: node_fields,
                });
            }
            "FLOAT" => {
                if fields.len() != 11 {
                    return Err(DockLayoutError::MalformedRecord {
                        line: line_no,
                        detail: "FLOAT 字段数量应为 11".to_string(),
                    });
                }
                let id = FloatingWindowId(parse_u64_field(fields[1], line_no, "浮动窗口标识")?);
                let title = unescape_text(fields[2], line_no)?;
                let rect = WindowRect {
                    x: parse_i32_field(fields[3], line_no, "窗口横坐标")?,
                    y: parse_i32_field(fields[4], line_no, "窗口纵坐标")?,
                    width: parse_u32_field(fields[5], line_no, "窗口宽度")?,
                    height: parse_u32_field(fields[6], line_no, "窗口高度")?,
                };
                let display_id = parse_u32_field(fields[7], line_no, "显示器编号")?;
                let always_on_top = parse_bool_field(fields[8], line_no, "置顶状态")?;
                let opacity_permille = parse_u16_field(fields[9], line_no, "不透明度")?;
                let minimized = parse_bool_field(fields[10], line_no, "最小化状态")?;
                floating_headers.push((
                    id,
                    title,
                    rect,
                    display_id,
                    always_on_top,
                    opacity_permille,
                    minimized,
                ));
                floating_tokens.push(Vec::new());
            }
            "FNODE" => {
                let current_bucket =
                    floating_tokens
                        .last_mut()
                        .ok_or_else(|| DockLayoutError::MalformedRecord {
                            line: line_no,
                            detail: "FNODE 出现在 FLOAT 声明之前".to_string(),
                        })?;
                let node_fields: Vec<String> =
                    fields[1..].iter().map(|s| (*s).to_string()).collect();
                current_bucket.push(NodeToken {
                    line: line_no,
                    fields: node_fields,
                });
            }
            other => {
                return Err(DockLayoutError::MalformedRecord {
                    line: line_no,
                    detail: format!("未知的记录类型：{}", other),
                });
            }
        }
    }

    let version = version.ok_or_else(|| DockLayoutError::MissingSection("VERSION".to_string()))?;
    let name = name.ok_or_else(|| DockLayoutError::MissingSection("NAME".to_string()))?;
    let mut root_cursor = 0usize;
    let root = parse_node_tokens(&root_tokens, &mut root_cursor)?;
    if root_cursor != root_tokens.len() {
        return Err(DockLayoutError::MalformedRecord {
            line: root_tokens[root_cursor].line,
            detail: "主布局树存在多余的节点记录".to_string(),
        });
    }

    let mut floating_windows = Vec::with_capacity(floating_headers.len());
    for (header, tokens) in floating_headers
        .into_iter()
        .zip(floating_tokens.into_iter())
    {
        let mut cursor = 0usize;
        let win_root = parse_node_tokens(&tokens, &mut cursor)?;
        if cursor != tokens.len() {
            return Err(DockLayoutError::MalformedRecord {
                line: tokens[cursor].line,
                detail: "浮动窗口布局树存在多余的节点记录".to_string(),
            });
        }
        floating_windows.push(FloatingWindowSpec {
            id: header.0,
            title: header.1,
            root: win_root,
            rect: header.2,
            display_id: header.3,
            always_on_top: header.4,
            opacity_permille: header.5,
            minimized: header.6,
        });
    }

    let doc = DockLayoutDocument {
        version,
        name,
        root,
        panes,
        floating_windows,
        dock_pins,
        active_pane,
        metadata,
    };
    validate_layout(&doc, policy)?;
    Ok(doc)
}

pub fn recover_layout(
    raw: &str,
    fallback: &DockLayoutDocument,
    policy: &LayoutPolicy,
) -> RecoveryOutcome {
    match deserialize_layout(raw, policy) {
        Ok(document) => RecoveryOutcome {
            document,
            used_fallback: false,
            reason: None,
            diagnostic: None,
        },
        Err(err) => {
            let reason = match err {
                DockLayoutError::ChecksumMismatch { .. } => RecoveryReason::ChecksumMismatch,
                DockLayoutError::IncompatibleVersion { .. } => RecoveryReason::IncompatibleVersion,
                DockLayoutError::InvalidHeader(_)
                | DockLayoutError::MalformedRecord { .. }
                | DockLayoutError::MissingSection(_) => RecoveryReason::CorruptedFormat,
                _ => RecoveryReason::ValidationFailed,
            };
            RecoveryOutcome {
                document: fallback.clone(),
                used_fallback: true,
                reason: Some(reason),
                diagnostic: Some(err.to_string()),
            }
        }
    }
}

fn replace_split_ratio(
    node: &mut LayoutNode,
    split_id: NodeId,
    new_ratio_bp: u16,
    policy: &LayoutPolicy,
) -> Result<bool, DockLayoutError> {
    match node {
        LayoutNode::TabGroup(_) => Ok(false),
        LayoutNode::Split(split) => {
            if split.id == split_id {
                if new_ratio_bp < policy.min_split_ratio_bp
                    || new_ratio_bp > policy.max_split_ratio_bp
                {
                    return Err(DockLayoutError::SplitRatioOutOfBounds {
                        split_id,
                        ratio_bp: new_ratio_bp,
                    });
                }
                if split.divider_locked {
                    return Err(DockLayoutError::InvalidField {
                        field: "分割线状态".to_string(),
                        detail: format!("分屏节点 {} 已锁定，禁止调整比例", split_id.0),
                    });
                }
                split.ratio_bp = new_ratio_bp;
                return Ok(true);
            }
            if replace_split_ratio(&mut split.first, split_id, new_ratio_bp, policy)? {
                return Ok(true);
            }
            replace_split_ratio(&mut split.second, split_id, new_ratio_bp, policy)
        }
    }
}

pub fn set_split_ratio(
    doc: &mut DockLayoutDocument,
    split_id: NodeId,
    new_ratio_bp: u16,
    policy: &LayoutPolicy,
) -> Result<(), DockLayoutError> {
    if replace_split_ratio(&mut doc.root, split_id, new_ratio_bp, policy)? {
        return Ok(());
    }
    for win in &mut doc.floating_windows {
        if replace_split_ratio(&mut win.root, split_id, new_ratio_bp, policy)? {
            return Ok(());
        }
    }
    Err(DockLayoutError::NodeNotFound(split_id))
}

fn remove_pane_from_node(node: &mut LayoutNode, pane_id: PaneId) -> (bool, bool) {
    match node {
        LayoutNode::TabGroup(group) => {
            if let Some(pos) = group.tabs.iter().position(|id| *id == pane_id) {
                group.tabs.remove(pos);
                if group.tabs.is_empty() {
                    group.active_tab_index = 0;
                    return (true, true);
                }
                if group.active_tab_index >= group.tabs.len() {
                    group.active_tab_index = group.tabs.len() - 1;
                }
                return (true, false);
            }
            (false, false)
        }
        LayoutNode::Split(split) => {
            let (removed_first, empty_first) = remove_pane_from_node(&mut split.first, pane_id);
            if removed_first {
                if empty_first {
                    let promoted = (*split.second).clone();
                    *node = promoted;
                }
                return (true, false);
            }
            let (removed_second, empty_second) = remove_pane_from_node(&mut split.second, pane_id);
            if removed_second {
                if empty_second {
                    let promoted = (*split.first).clone();
                    *node = promoted;
                }
                return (true, false);
            }
            (false, false)
        }
    }
}

pub fn close_pane(
    doc: &mut DockLayoutDocument,
    pane_id: PaneId,
    policy: &LayoutPolicy,
) -> Result<(), DockLayoutError> {
    let desc = doc
        .panes
        .get(&pane_id)
        .ok_or(DockLayoutError::PaneNotFound(pane_id))?;
    if !desc.closable {
        return Err(DockLayoutError::InvalidField {
            field: "面板关闭权限".to_string(),
            detail: format!("面板 {} 不可关闭", pane_id.0),
        });
    }
    let (removed_root, empty_root) = remove_pane_from_node(&mut doc.root, pane_id);
    if removed_root {
        if empty_root {
            return Err(DockLayoutError::EmptyTabGroup(match &doc.root {
                LayoutNode::TabGroup(g) => g.id,
                LayoutNode::Split(s) => s.id,
            }));
        }
    } else {
        let mut found_in_floating = false;
        let mut remove_window_idx: Option<usize> = None;
        for (idx, win) in doc.floating_windows.iter_mut().enumerate() {
            let (removed, empty) = remove_pane_from_node(&mut win.root, pane_id);
            if removed {
                found_in_floating = true;
                if empty {
                    remove_window_idx = Some(idx);
                }
                break;
            }
        }
        if !found_in_floating {
            return Err(DockLayoutError::PaneNotFound(pane_id));
        }
        if let Some(idx) = remove_window_idx {
            doc.floating_windows.remove(idx);
        }
    }
    doc.panes.remove(&pane_id);
    doc.dock_pins.retain(|_, id| *id != pane_id);
    if doc.active_pane == Some(pane_id) {
        doc.active_pane = doc.panes.keys().next().copied();
    }
    validate_layout(doc, policy)?;
    Ok(())
}

fn split_group_in_node(
    node: &mut LayoutNode,
    target_group_id: NodeId,
    new_split_id: NodeId,
    axis: SplitAxis,
    ratio_bp: u16,
    new_group: TabGroupNode,
    insert_first: bool,
) -> bool {
    match node {
        LayoutNode::TabGroup(group) => {
            if group.id == target_group_id {
                let existing = Box::new(LayoutNode::TabGroup(group.clone()));
                let added = Box::new(LayoutNode::TabGroup(new_group));
                let (first, second) = if insert_first {
                    (added, existing)
                } else {
                    (existing, added)
                };
                *node = LayoutNode::Split(SplitNode {
                    id: new_split_id,
                    axis,
                    ratio_bp,
                    divider_locked: false,
                    first,
                    second,
                });
                true
            } else {
                false
            }
        }
        LayoutNode::Split(split) => {
            if split_group_in_node(
                &mut split.first,
                target_group_id,
                new_split_id,
                axis,
                ratio_bp,
                new_group.clone(),
                insert_first,
            ) {
                return true;
            }
            split_group_in_node(
                &mut split.second,
                target_group_id,
                new_split_id,
                axis,
                ratio_bp,
                new_group,
                insert_first,
            )
        }
    }
}

pub fn split_group_with_new_pane(
    doc: &mut DockLayoutDocument,
    target_group_id: NodeId,
    new_split_id: NodeId,
    new_group_id: NodeId,
    axis: SplitAxis,
    ratio_bp: u16,
    pane: PaneDescriptor,
    insert_first: bool,
    policy: &LayoutPolicy,
) -> Result<(), DockLayoutError> {
    if doc.panes.contains_key(&pane.id) {
        return Err(DockLayoutError::DuplicatePaneId(pane.id));
    }
    let pane_id = pane.id;
    let new_group = TabGroupNode {
        id: new_group_id,
        tabs: vec![pane_id],
        active_tab_index: 0,
        collapsed: false,
        tab_bar_position: TabBarPosition::Top,
        lock_order: false,
    };
    let mut candidate = doc.clone();
    candidate.panes.insert(pane_id, pane);
    let inserted = split_group_in_node(
        &mut candidate.root,
        target_group_id,
        new_split_id,
        axis,
        ratio_bp,
        new_group,
        insert_first,
    );
    if !inserted {
        return Err(DockLayoutError::NodeNotFound(target_group_id));
    }
    validate_layout(&candidate, policy)?;
    *doc = candidate;
    Ok(())
}

fn collect_split_ratios(node: &LayoutNode, out: &mut BTreeMap<NodeId, (SplitAxis, u16)>) {
    if let LayoutNode::Split(split) = node {
        out.insert(split.id, (split.axis, split.ratio_bp));
        collect_split_ratios(&split.first, out);
        collect_split_ratios(&split.second, out);
    }
}

pub fn diff_layouts(before: &DockLayoutDocument, after: &DockLayoutDocument) -> LayoutDiff {
    let mut added_panes = BTreeSet::new();
    let mut removed_panes = BTreeSet::new();
    let mut modified_panes = BTreeSet::new();
    for (id, desc) in &after.panes {
        match before.panes.get(id) {
            None => {
                added_panes.insert(*id);
            }
            Some(prev) => {
                if prev != desc {
                    modified_panes.insert(*id);
                }
            }
        }
    }
    for id in before.panes.keys() {
        if !after.panes.contains_key(id) {
            removed_panes.insert(*id);
        }
    }
    let mut before_splits = BTreeMap::new();
    let mut after_splits = BTreeMap::new();
    collect_split_ratios(&before.root, &mut before_splits);
    collect_split_ratios(&after.root, &mut after_splits);
    let mut changed_splits = BTreeSet::new();
    for (id, val) in &after_splits {
        if before_splits.get(id) != Some(val) {
            changed_splits.insert(*id);
        }
    }
    for id in before_splits.keys() {
        if !after_splits.contains_key(id) {
            changed_splits.insert(*id);
        }
    }
    LayoutDiff {
        added_panes,
        removed_panes,
        modified_panes,
        changed_splits,
        root_changed: before.root != after.root,
        floating_changed: before.floating_windows != after.floating_windows,
    }
}

pub fn format_layout_summary(doc: &DockLayoutDocument, metrics: &LayoutMetrics) -> String {
    format!(
        "布局「{}」v{}.{}：节点 {}（分屏 {} / 标签组 {}），面板 {}（可见 {} / 固定 {}），浮动窗口 {}，最大深度 {}",
        doc.name,
        doc.version.major,
        doc.version.minor,
        metrics.node_count,
        metrics.split_count,
        metrics.tab_group_count,
        metrics.pane_count,
        metrics.visible_pane_count,
        metrics.pinned_pane_count,
        metrics.floating_count,
        metrics.max_depth
    )
}
