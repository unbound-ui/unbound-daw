use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_MAX_HISTORY: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PanelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonitorId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayoutRevision(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanelKind {
    Mixer,
    PianoRoll,
    Playlist,
    Inspector,
    PluginWindow,
    Browser,
    MasterMeter,
    Transport,
    AutomationEditor,
    Console,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DockZone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapEdgeKind {
    Left,
    Right,
    Top,
    Bottom,
    CenterX,
    CenterY,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapTargetKind {
    WorkspaceEdge,
    MonitorWorkArea,
    FloatingWindow,
    DockSplitDivider,
    GridLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Result<Self, DockLayoutError> {
        if width <= 0 || height <= 0 {
            return Err(DockLayoutError::InvalidRect(format!(
                "矩形宽高必须为正整数，当前为 {width}x{height}"
            )));
        }
        if x.checked_add(width).is_none() || y.checked_add(height).is_none() {
            return Err(DockLayoutError::InvalidRect(
                "矩形右边界或下边界发生整数溢出".to_string(),
            ));
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.x.checked_add(self.width).is_some()
            && self.y.checked_add(self.height).is_some()
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub fn center_x(&self) -> i32 {
        self.x.saturating_add(self.width / 2)
    }

    pub fn center_y(&self) -> i32 {
        self.y.saturating_add(self.height / 2)
    }

    pub fn contains_point(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = self.right().min(other.right());
        let y2 = self.bottom().min(other.bottom());
        if x2 > x1 && y2 > y1 {
            Some(Self {
                x: x1,
                y: y1,
                width: x2 - x1,
                height: y2 - y1,
            })
        } else {
            None
        }
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x1 = self.x.min(other.x);
        let y1 = self.y.min(other.y);
        let x2 = self.right().max(other.right());
        let y2 = self.bottom().max(other.bottom());
        Self {
            x: x1,
            y: y1,
            width: x2.saturating_sub(x1),
            height: y2.saturating_sub(y1),
        }
    }

    pub fn clamp_to_work_area(&self, area: &Rect, keep_visible_px: i32) -> Rect {
        let min_vis = keep_visible_px.max(1).min(area.width).min(area.height);
        let width = self.width.max(1).min(area.width);
        let height = self.height.max(1).min(area.height);
        let min_x = area.x.saturating_sub(width.saturating_sub(min_vis));
        let max_x = area.right().saturating_sub(min_vis);
        let min_y = area.y;
        let max_y = area.bottom().saturating_sub(min_vis);
        let x = self.x.clamp(min_x, max_x.max(min_x));
        let y = self.y.clamp(min_y, max_y.max(min_y));
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeConstraint {
    pub min_width: i32,
    pub min_height: i32,
    pub max_width: Option<i32>,
    pub max_height: Option<i32>,
    pub preferred_width: i32,
    pub preferred_height: i32,
}

impl SizeConstraint {
    pub fn default_panel() -> Self {
        Self {
            min_width: 120,
            min_height: 80,
            max_width: None,
            max_height: None,
            preferred_width: 320,
            preferred_height: 240,
        }
    }

    pub fn validate(&self) -> Result<(), DockLayoutError> {
        if self.min_width <= 0 || self.min_height <= 0 {
            return Err(DockLayoutError::InvalidConstraint(
                "最小宽高必须为正整数".to_string(),
            ));
        }
        if let Some(mw) = self.max_width
            && mw < self.min_width
        {
            return Err(DockLayoutError::InvalidConstraint(format!(
                "最大宽度 {mw} 小于最小宽度 {}",
                self.min_width
            )));
        }
        if let Some(mh) = self.max_height
            && mh < self.min_height
        {
            return Err(DockLayoutError::InvalidConstraint(format!(
                "最大高度 {mh} 小于最小高度 {}",
                self.min_height
            )));
        }
        if self.preferred_width < self.min_width || self.preferred_height < self.min_height {
            return Err(DockLayoutError::InvalidConstraint(
                "首选尺寸不能小于最小尺寸".to_string(),
            ));
        }
        if let Some(mw) = self.max_width
            && self.preferred_width > mw
        {
            return Err(DockLayoutError::InvalidConstraint(
                "首选宽度不能大于最大宽度".to_string(),
            ));
        }
        if let Some(mh) = self.max_height
            && self.preferred_height > mh
        {
            return Err(DockLayoutError::InvalidConstraint(
                "首选高度不能大于最大高度".to_string(),
            ));
        }
        Ok(())
    }

    pub fn clamp_size(&self, width: i32, height: i32) -> (i32, i32) {
        let mut w = width.max(self.min_width);
        let mut h = height.max(self.min_height);
        if let Some(mw) = self.max_width {
            w = w.min(mw);
        }
        if let Some(mh) = self.max_height {
            h = h.min(mh);
        }
        (w, h)
    }

    pub fn is_satisfied_by(&self, rect: &Rect) -> bool {
        if rect.width < self.min_width || rect.height < self.min_height {
            return false;
        }
        if let Some(mw) = self.max_width
            && rect.width > mw
        {
            return false;
        }
        if let Some(mh) = self.max_height
            && rect.height > mh
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub id: MonitorId,
    pub label: String,
    pub work_area: Rect,
    pub scale_permille: u32,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn validate(&self) -> Result<(), DockLayoutError> {
        if self.label.trim().is_empty() {
            return Err(DockLayoutError::EmptyTitle);
        }
        if !self.work_area.is_valid() {
            return Err(DockLayoutError::InvalidRect(
                "显示器工作区矩形无效".to_string(),
            ));
        }
        if self.scale_permille < 500 || self.scale_permille > 4000 {
            return Err(DockLayoutError::InvalidConstraint(format!(
                "显示器缩放比例超出允许范围 [500, 4000]：{}",
                self.scale_permille
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelDescriptor {
    pub id: PanelId,
    pub title: String,
    pub kind: PanelKind,
    pub constraints: SizeConstraint,
    pub allow_float: bool,
    pub allow_dock: bool,
    pub allow_tab: bool,
    pub allow_close: bool,
    pub preferred_zone: DockZone,
}

impl PanelDescriptor {
    pub fn new(id: PanelId, title: &str, kind: PanelKind) -> Result<Self, DockLayoutError> {
        if title.trim().is_empty() {
            return Err(DockLayoutError::EmptyTitle);
        }
        Ok(Self {
            id,
            title: title.to_string(),
            kind,
            constraints: SizeConstraint::default_panel(),
            allow_float: true,
            allow_dock: true,
            allow_tab: true,
            allow_close: true,
            preferred_zone: DockZone::Center,
        })
    }

    pub fn validate(&self) -> Result<(), DockLayoutError> {
        if self.title.trim().is_empty() {
            return Err(DockLayoutError::EmptyTitle);
        }
        self.constraints.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingWindowState {
    pub panel_id: PanelId,
    pub bounds: Rect,
    pub z_order: u32,
    pub opacity_permille: u16,
    pub pinned: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub monitor_id: MonitorId,
    pub restore_bounds: Option<Rect>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockNode {
    Leaf {
        id: NodeId,
        tabs: Vec<PanelId>,
        active_tab: usize,
    },
    Split {
        id: NodeId,
        axis: SplitAxis,
        ratio_bps: u16,
        first: Box<DockNode>,
        second: Box<DockNode>,
        divider_thickness: i32,
    },
}

impl DockNode {
    pub fn node_id(&self) -> NodeId {
        match self {
            DockNode::Leaf { id, .. } | DockNode::Split { id, .. } => *id,
        }
    }

    pub fn max_depth(&self) -> usize {
        match self {
            DockNode::Leaf { .. } => 1,
            DockNode::Split { first, second, .. } => 1 + first.max_depth().max(second.max_depth()),
        }
    }

    pub fn leaf_count(&self) -> usize {
        match self {
            DockNode::Leaf { .. } => 1,
            DockNode::Split { first, second, .. } => first.leaf_count() + second.leaf_count(),
        }
    }

    pub fn split_count(&self) -> usize {
        match self {
            DockNode::Leaf { .. } => 0,
            DockNode::Split { first, second, .. } => 1 + first.split_count() + second.split_count(),
        }
    }

    pub fn collect_panels(&self, out: &mut Vec<PanelId>) {
        match self {
            DockNode::Leaf { tabs, .. } => {
                out.extend(tabs.iter().copied());
            }
            DockNode::Split { first, second, .. } => {
                first.collect_panels(out);
                second.collect_panels(out);
            }
        }
    }

    pub fn find_panel_leaf(&self, target: PanelId) -> Option<NodeId> {
        match self {
            DockNode::Leaf { id, tabs, .. } => {
                if tabs.contains(&target) {
                    Some(*id)
                } else {
                    None
                }
            }
            DockNode::Split { first, second, .. } => first
                .find_panel_leaf(target)
                .or_else(|| second.find_panel_leaf(target)),
        }
    }

    pub fn node_depth(&self, target: NodeId, current: usize) -> Option<usize> {
        if self.node_id() == target {
            return Some(current);
        }
        match self {
            DockNode::Leaf { .. } => None,
            DockNode::Split { first, second, .. } => first
                .node_depth(target, current + 1)
                .or_else(|| second.node_depth(target, current + 1)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPolicy {
    pub threshold_px: i32,
    pub grid_step_px: i32,
    pub enable_workspace_snap: bool,
    pub enable_monitor_snap: bool,
    pub enable_window_snap: bool,
    pub enable_divider_snap: bool,
    pub enable_grid_snap: bool,
    pub gap_px: i32,
    pub keep_titlebar_visible_px: i32,
    pub max_dock_depth: usize,
    pub max_tabs_per_leaf: usize,
    pub min_split_ratio_bps: u16,
    pub max_split_ratio_bps: u16,
    pub divider_thickness_px: i32,
}

impl Default for SnapPolicy {
    fn default() -> Self {
        Self {
            threshold_px: 12,
            grid_step_px: 16,
            enable_workspace_snap: true,
            enable_monitor_snap: true,
            enable_window_snap: true,
            enable_divider_snap: true,
            enable_grid_snap: false,
            gap_px: 0,
            keep_titlebar_visible_px: 32,
            max_dock_depth: 8,
            max_tabs_per_leaf: 12,
            min_split_ratio_bps: 1000,
            max_split_ratio_bps: 9000,
            divider_thickness_px: 4,
        }
    }
}

impl SnapPolicy {
    pub fn validate(&self) -> Result<(), DockLayoutError> {
        if self.threshold_px < 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "吸附阈值不能为负数".to_string(),
            ));
        }
        if self.grid_step_px <= 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "网格步长必须为正整数".to_string(),
            ));
        }
        if self.gap_px < 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "吸附间距不能为负数".to_string(),
            ));
        }
        if self.keep_titlebar_visible_px <= 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "标题栏最小可见高度必须为正整数".to_string(),
            ));
        }
        if self.max_dock_depth == 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "停靠树最大深度必须大于零".to_string(),
            ));
        }
        if self.max_tabs_per_leaf == 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "单个停靠叶节点最大标签页数必须大于零".to_string(),
            ));
        }
        if self.min_split_ratio_bps == 0
            || self.max_split_ratio_bps >= 10000
            || self.min_split_ratio_bps >= self.max_split_ratio_bps
        {
            return Err(DockLayoutError::InvalidPolicy(
                "分割比例上下限必须满足 0 < min < max < 10000".to_string(),
            ));
        }
        if self.divider_thickness_px < 0 {
            return Err(DockLayoutError::InvalidPolicy(
                "分割条厚度不能为负数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapGuide {
    pub edge: SnapEdgeKind,
    pub position: i32,
    pub span_start: i32,
    pub span_end: i32,
    pub target_kind: SnapTargetKind,
    pub target_id: Option<u64>,
    pub distance_px: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockDropTarget {
    pub target_leaf: NodeId,
    pub zone: DockZone,
    pub preview_rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapProposal {
    pub snapped_bounds: Rect,
    pub delta_x: i32,
    pub delta_y: i32,
    pub guides: Vec<SnapGuide>,
    pub dock_preview: Option<DockDropTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRect {
    pub node_id: NodeId,
    pub rect: Rect,
    pub tabs: Vec<PanelId>,
    pub active_panel: Option<PanelId>,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DividerGeometry {
    pub split_node_id: NodeId,
    pub axis: SplitAxis,
    pub rect: Rect,
    pub ratio_bps: u16,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutSnapshot {
    pub root: Option<DockNode>,
    pub floating: BTreeMap<PanelId, FloatingWindowState>,
    pub panels: BTreeMap<PanelId, PanelDescriptor>,
    pub revision: LayoutRevision,
    pub next_node_id: u64,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutAuditReport {
    pub is_valid: bool,
    pub total_panels: usize,
    pub docked_panels: usize,
    pub floating_panels: usize,
    pub leaf_count: usize,
    pub split_count: usize,
    pub max_depth: usize,
    pub orphan_panels: Vec<PanelId>,
    pub duplicate_panels: Vec<PanelId>,
    pub constraint_violations: Vec<String>,
    pub offscreen_windows: Vec<PanelId>,
    pub checksum: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockLayoutError {
    EmptyTitle,
    DuplicatePanel(PanelId),
    PanelNotFound(PanelId),
    NodeNotFound(NodeId),
    MonitorNotFound(MonitorId),
    InvalidRect(String),
    InvalidConstraint(String),
    InvalidPolicy(String),
    DockDisallowed(PanelId),
    FloatDisallowed(PanelId),
    TabDisallowed(PanelId),
    CloseDisallowed(PanelId),
    MaxDepthExceeded {
        current: usize,
        limit: usize,
    },
    MaxTabsExceeded {
        node_id: NodeId,
        limit: usize,
    },
    SplitRatioOutOfRange {
        ratio_bps: u16,
        min_bps: u16,
        max_bps: u16,
    },
    NotASplitNode(NodeId),
    NotALeafNode(NodeId),
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidState(String),
    EmptyWorkspace,
}

impl fmt::Display for DockLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DockLayoutError::EmptyTitle => write!(f, "标题或名称不能为空"),
            DockLayoutError::DuplicatePanel(id) => write!(f, "面板已存在：{}", id.0),
            DockLayoutError::PanelNotFound(id) => write!(f, "未找到面板：{}", id.0),
            DockLayoutError::NodeNotFound(id) => write!(f, "未找到布局节点：{}", id.0),
            DockLayoutError::MonitorNotFound(id) => write!(f, "未找到显示器：{}", id.0),
            DockLayoutError::InvalidRect(msg) => write!(f, "非法矩形：{msg}"),
            DockLayoutError::InvalidConstraint(msg) => write!(f, "非法约束：{msg}"),
            DockLayoutError::InvalidPolicy(msg) => write!(f, "非法吸附策略：{msg}"),
            DockLayoutError::DockDisallowed(id) => write!(f, "面板禁止停靠：{}", id.0),
            DockLayoutError::FloatDisallowed(id) => write!(f, "面板禁止浮动：{}", id.0),
            DockLayoutError::TabDisallowed(id) => write!(f, "面板禁止合并为标签页：{}", id.0),
            DockLayoutError::CloseDisallowed(id) => write!(f, "面板禁止关闭：{}", id.0),
            DockLayoutError::MaxDepthExceeded { current, limit } => {
                write!(f, "停靠树深度超限：当前 {current}，上限 {limit}")
            }
            DockLayoutError::MaxTabsExceeded { node_id, limit } => {
                write!(f, "节点 {} 标签页数已达上限 {limit}", node_id.0)
            }
            DockLayoutError::SplitRatioOutOfRange {
                ratio_bps,
                min_bps,
                max_bps,
            } => write!(
                f,
                "分割比例 {ratio_bps} 超出允许范围 [{min_bps}, {max_bps}]"
            ),
            DockLayoutError::NotASplitNode(id) => write!(f, "节点 {} 不是分割节点", id.0),
            DockLayoutError::NotALeafNode(id) => write!(f, "节点 {} 不是叶节点", id.0),
            DockLayoutError::SnapshotChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不匹配：期望 {expected:#x}，实际 {actual:#x}")
            }
            DockLayoutError::InvalidState(msg) => write!(f, "非法状态：{msg}"),
            DockLayoutError::EmptyWorkspace => write!(f, "工作区至少需要一个显示器"),
        }
    }
}

impl Error for DockLayoutError {}

struct FnvHasher(u64);

impl FnvHasher {
    fn new() -> Self {
        Self(FNV_OFFSET_BASIS)
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    fn write_rect(&mut self, r: &Rect) {
        self.write_i32(r.x);
        self.write_i32(r.y);
        self.write_i32(r.width);
        self.write_i32(r.height);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

fn hash_dock_node(hasher: &mut FnvHasher, node: &DockNode) {
    match node {
        DockNode::Leaf {
            id,
            tabs,
            active_tab,
        } => {
            hasher.write_u8(1);
            hasher.write_u64(id.0);
            hasher.write_u64(*active_tab as u64);
            hasher.write_u64(tabs.len() as u64);
            for tab in tabs {
                hasher.write_u64(tab.0);
            }
        }
        DockNode::Split {
            id,
            axis,
            ratio_bps,
            first,
            second,
            divider_thickness,
        } => {
            hasher.write_u8(2);
            hasher.write_u64(id.0);
            hasher.write_u8(match axis {
                SplitAxis::Horizontal => 0,
                SplitAxis::Vertical => 1,
            });
            hasher.write_u16(*ratio_bps);
            hasher.write_i32(*divider_thickness);
            hash_dock_node(hasher, first);
            hash_dock_node(hasher, second);
        }
    }
}

fn compute_snapshot_checksum(
    root: &Option<DockNode>,
    floating: &BTreeMap<PanelId, FloatingWindowState>,
    panels: &BTreeMap<PanelId, PanelDescriptor>,
    revision: LayoutRevision,
    next_node_id: u64,
) -> u64 {
    let mut h = FnvHasher::new();
    h.write_u64(revision.0);
    h.write_u64(next_node_id);
    if let Some(r) = root {
        h.write_u8(1);
        hash_dock_node(&mut h, r);
    } else {
        h.write_u8(0);
    }
    h.write_u64(floating.len() as u64);
    for (pid, st) in floating {
        h.write_u64(pid.0);
        h.write_rect(&st.bounds);
        h.write_u32(st.z_order);
        h.write_u16(st.opacity_permille);
        h.write_bool(st.pinned);
        h.write_bool(st.minimized);
        h.write_bool(st.maximized);
        h.write_u32(st.monitor_id.0);
        if let Some(rb) = &st.restore_bounds {
            h.write_u8(1);
            h.write_rect(rb);
        } else {
            h.write_u8(0);
        }
    }
    h.write_u64(panels.len() as u64);
    for (pid, desc) in panels {
        h.write_u64(pid.0);
        h.write_str(&desc.title);
        h.write_u8(desc.kind as u8);
        h.write_bool(desc.allow_float);
        h.write_bool(desc.allow_dock);
        h.write_bool(desc.allow_tab);
        h.write_bool(desc.allow_close);
        h.write_u8(desc.preferred_zone as u8);
    }
    h.finish()
}

pub struct DockSnapLayoutWorkspace {
    policy: SnapPolicy,
    monitors: BTreeMap<MonitorId, MonitorInfo>,
    panels: BTreeMap<PanelId, PanelDescriptor>,
    root: Option<DockNode>,
    floating: BTreeMap<PanelId, FloatingWindowState>,
    next_node_id: u64,
    revision: u64,
    undo_stack: Vec<LayoutSnapshot>,
    redo_stack: Vec<LayoutSnapshot>,
    max_history: usize,
}

impl DockSnapLayoutWorkspace {
    pub fn new(policy: SnapPolicy, primary_monitor: MonitorInfo) -> Result<Self, DockLayoutError> {
        policy.validate()?;
        primary_monitor.validate()?;
        let mut monitors = BTreeMap::new();
        monitors.insert(primary_monitor.id, primary_monitor);
        Ok(Self {
            policy,
            monitors,
            panels: BTreeMap::new(),
            root: None,
            floating: BTreeMap::new(),
            next_node_id: 1,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
        })
    }

    pub fn policy(&self) -> &SnapPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: SnapPolicy) -> Result<(), DockLayoutError> {
        policy.validate()?;
        self.policy = policy;
        self.bump_revision();
        Ok(())
    }

    pub fn revision(&self) -> LayoutRevision {
        LayoutRevision(self.revision)
    }

    pub fn root(&self) -> Option<&DockNode> {
        self.root.as_ref()
    }

    pub fn floating_windows(&self) -> &BTreeMap<PanelId, FloatingWindowState> {
        &self.floating
    }

    pub fn panels(&self) -> &BTreeMap<PanelId, PanelDescriptor> {
        &self.panels
    }

    pub fn monitors(&self) -> &BTreeMap<MonitorId, MonitorInfo> {
        &self.monitors
    }

    pub fn add_monitor(&mut self, info: MonitorInfo) -> Result<(), DockLayoutError> {
        info.validate()?;
        if info.is_primary {
            for existing in self.monitors.values_mut() {
                existing.is_primary = false;
            }
        }
        self.monitors.insert(info.id, info);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_monitor(&mut self, monitor_id: MonitorId) -> Result<(), DockLayoutError> {
        if !self.monitors.contains_key(&monitor_id) {
            return Err(DockLayoutError::MonitorNotFound(monitor_id));
        }
        if self.monitors.len() <= 1 {
            return Err(DockLayoutError::EmptyWorkspace);
        }
        self.monitors.remove(&monitor_id);
        if !self.monitors.values().any(|m| m.is_primary)
            && let Some(first) = self.monitors.values_mut().next()
        {
            first.is_primary = true;
        }
        self.reconcile_monitors();
        self.bump_revision();
        Ok(())
    }

    pub fn primary_monitor(&self) -> Result<&MonitorInfo, DockLayoutError> {
        if let Some(m) = self.monitors.values().find(|m| m.is_primary) {
            return Ok(m);
        }
        self.monitors
            .values()
            .next()
            .ok_or(DockLayoutError::EmptyWorkspace)
    }

    pub fn register_panel(&mut self, desc: PanelDescriptor) -> Result<(), DockLayoutError> {
        desc.validate()?;
        if self.panels.contains_key(&desc.id) {
            return Err(DockLayoutError::DuplicatePanel(desc.id));
        }
        self.push_undo();
        self.panels.insert(desc.id, desc);
        self.bump_revision();
        Ok(())
    }

    pub fn dock_panel_to_root(&mut self, panel_id: PanelId) -> Result<NodeId, DockLayoutError> {
        let desc = self
            .panels
            .get(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        if !desc.allow_dock {
            return Err(DockLayoutError::DockDisallowed(panel_id));
        }
        let allow_tab = desc.allow_tab;
        self.push_undo();
        self.detach_panel_internal(panel_id);
        if let Some(root) = self.root.as_ref() {
            let root_id = root.node_id();
            if allow_tab && let Some(first_leaf) = find_first_leaf_id(root) {
                match insert_into_dock_node(
                    self.root.as_mut(),
                    first_leaf,
                    panel_id,
                    DockZone::Tab,
                    1,
                    &self.policy,
                    &mut self.next_node_id,
                ) {
                    Ok(nid) => {
                        self.bump_revision();
                        return Ok(nid);
                    }
                    Err(e) => {
                        self.restore_last_undo();
                        return Err(e);
                    }
                }
            }
            let zone = self
                .panels
                .get(&panel_id)
                .map(|p| p.preferred_zone)
                .unwrap_or(DockZone::Right);
            match insert_into_dock_node(
                self.root.as_mut(),
                root_id,
                panel_id,
                zone,
                1,
                &self.policy,
                &mut self.next_node_id,
            ) {
                Ok(nid) => {
                    self.bump_revision();
                    Ok(nid)
                }
                Err(e) => {
                    self.restore_last_undo();
                    Err(e)
                }
            }
        } else {
            let nid = self.alloc_node_id();
            self.root = Some(DockNode::Leaf {
                id: nid,
                tabs: vec![panel_id],
                active_tab: 0,
            });
            self.bump_revision();
            Ok(nid)
        }
    }

    pub fn dock_panel(
        &mut self,
        panel_id: PanelId,
        target_node: NodeId,
        zone: DockZone,
    ) -> Result<NodeId, DockLayoutError> {
        let desc = self
            .panels
            .get(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        if !desc.allow_dock {
            return Err(DockLayoutError::DockDisallowed(panel_id));
        }
        if matches!(zone, DockZone::Tab | DockZone::Center) && !desc.allow_tab {
            return Err(DockLayoutError::TabDisallowed(panel_id));
        }
        self.push_undo();
        self.detach_panel_internal(panel_id);
        let result = insert_into_dock_node(
            self.root.as_mut(),
            target_node,
            panel_id,
            zone,
            1,
            &self.policy,
            &mut self.next_node_id,
        );
        match result {
            Ok(nid) => {
                self.bump_revision();
                Ok(nid)
            }
            Err(e) => {
                self.restore_last_undo();
                Err(e)
            }
        }
    }

    pub fn undock_to_floating(
        &mut self,
        panel_id: PanelId,
        desired_bounds: Rect,
    ) -> Result<Rect, DockLayoutError> {
        let desc = self
            .panels
            .get(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        if !desc.allow_float {
            return Err(DockLayoutError::FloatDisallowed(panel_id));
        }
        if !desired_bounds.is_valid() {
            return Err(DockLayoutError::InvalidRect(
                "浮动窗口目标矩形无效".to_string(),
            ));
        }
        let constraints = desc.constraints;
        let (cw, ch) = constraints.clamp_size(desired_bounds.width, desired_bounds.height);
        let sized = Rect::new(desired_bounds.x, desired_bounds.y, cw, ch)?;
        let monitor = self.find_best_monitor_for_rect(&sized)?.clone();
        let clamped =
            sized.clamp_to_work_area(&monitor.work_area, self.policy.keep_titlebar_visible_px);
        let next_z = self
            .floating
            .values()
            .map(|w| w.z_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.push_undo();
        self.detach_panel_internal(panel_id);
        self.floating.insert(
            panel_id,
            FloatingWindowState {
                panel_id,
                bounds: clamped,
                z_order: next_z,
                opacity_permille: 1000,
                pinned: false,
                minimized: false,
                maximized: false,
                monitor_id: monitor.id,
                restore_bounds: None,
            },
        );
        self.bump_revision();
        Ok(clamped)
    }

    pub fn close_panel(&mut self, panel_id: PanelId) -> Result<(), DockLayoutError> {
        let desc = self
            .panels
            .get(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        if !desc.allow_close {
            return Err(DockLayoutError::CloseDisallowed(panel_id));
        }
        self.push_undo();
        self.detach_panel_internal(panel_id);
        self.bump_revision();
        Ok(())
    }

    pub fn set_active_tab(
        &mut self,
        leaf_id: NodeId,
        panel_id: PanelId,
    ) -> Result<(), DockLayoutError> {
        if !self.panels.contains_key(&panel_id) {
            return Err(DockLayoutError::PanelNotFound(panel_id));
        }
        let root = self
            .root
            .as_mut()
            .ok_or(DockLayoutError::NodeNotFound(leaf_id))?;
        let node = find_node_mut(root, leaf_id).ok_or(DockLayoutError::NodeNotFound(leaf_id))?;
        match node {
            DockNode::Leaf {
                tabs, active_tab, ..
            } => {
                let pos = tabs
                    .iter()
                    .position(|p| *p == panel_id)
                    .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
                *active_tab = pos;
                self.bump_revision();
                Ok(())
            }
            DockNode::Split { .. } => Err(DockLayoutError::NotALeafNode(leaf_id)),
        }
    }

    pub fn resize_split(
        &mut self,
        split_node_id: NodeId,
        new_ratio_bps: u16,
    ) -> Result<(), DockLayoutError> {
        if new_ratio_bps < self.policy.min_split_ratio_bps
            || new_ratio_bps > self.policy.max_split_ratio_bps
        {
            return Err(DockLayoutError::SplitRatioOutOfRange {
                ratio_bps: new_ratio_bps,
                min_bps: self.policy.min_split_ratio_bps,
                max_bps: self.policy.max_split_ratio_bps,
            });
        }
        let root = self
            .root
            .as_mut()
            .ok_or(DockLayoutError::NodeNotFound(split_node_id))?;
        let node = find_node_mut(root, split_node_id)
            .ok_or(DockLayoutError::NodeNotFound(split_node_id))?;
        match node {
            DockNode::Split { ratio_bps, .. } => {
                *ratio_bps = new_ratio_bps;
                self.bump_revision();
                Ok(())
            }
            DockNode::Leaf { .. } => Err(DockLayoutError::NotASplitNode(split_node_id)),
        }
    }

    pub fn bring_to_front(&mut self, panel_id: PanelId) -> Result<u32, DockLayoutError> {
        if !self.floating.contains_key(&panel_id) {
            return Err(DockLayoutError::PanelNotFound(panel_id));
        }
        let top_z = self
            .floating
            .values()
            .map(|w| w.z_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        if let Some(w) = self.floating.get_mut(&panel_id) {
            w.z_order = top_z;
        }
        self.bump_revision();
        Ok(top_z)
    }

    pub fn toggle_pin(&mut self, panel_id: PanelId) -> Result<bool, DockLayoutError> {
        let w = self
            .floating
            .get_mut(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        w.pinned = !w.pinned;
        let state = w.pinned;
        self.bump_revision();
        Ok(state)
    }

    pub fn toggle_maximize(&mut self, panel_id: PanelId) -> Result<Rect, DockLayoutError> {
        let (monitor_id, current_maximized, restore_bounds, current_bounds) = {
            let w = self
                .floating
                .get(&panel_id)
                .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
            (w.monitor_id, w.maximized, w.restore_bounds, w.bounds)
        };
        let area = self
            .monitors
            .get(&monitor_id)
            .ok_or(DockLayoutError::MonitorNotFound(monitor_id))?
            .work_area;
        let w = self
            .floating
            .get_mut(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        if current_maximized {
            let target = restore_bounds.unwrap_or(current_bounds);
            w.bounds = target;
            w.maximized = false;
            w.restore_bounds = None;
        } else {
            w.restore_bounds = Some(current_bounds);
            w.bounds = area;
            w.maximized = true;
            w.minimized = false;
        }
        let resulting = w.bounds;
        self.bump_revision();
        Ok(resulting)
    }

    pub fn compute_snap(
        &self,
        moving_panel: PanelId,
        desired_bounds: Rect,
        workspace_rect: Rect,
    ) -> Result<SnapProposal, DockLayoutError> {
        if !desired_bounds.is_valid() {
            return Err(DockLayoutError::InvalidRect("移动目标矩形无效".to_string()));
        }
        if !workspace_rect.is_valid() {
            return Err(DockLayoutError::InvalidRect("工作区矩形无效".to_string()));
        }
        let threshold = self.policy.threshold_px;
        let gap = self.policy.gap_px;
        let mut best_dx: Option<(i32, i32, SnapGuide)> = None;
        let mut best_dy: Option<(i32, i32, SnapGuide)> = None;

        let try_x = |best: &mut Option<(i32, i32, SnapGuide)>, delta: i32, guide: SnapGuide| {
            let dist = delta.abs();
            if dist <= threshold {
                let replace = match best {
                    None => true,
                    Some((prev_dist, _, _)) => dist < *prev_dist,
                };
                if replace {
                    *best = Some((dist, delta, guide));
                }
            }
        };

        let try_y = |best: &mut Option<(i32, i32, SnapGuide)>, delta: i32, guide: SnapGuide| {
            let dist = delta.abs();
            if dist <= threshold {
                let replace = match best {
                    None => true,
                    Some((prev_dist, _, _)) => dist < *prev_dist,
                };
                if replace {
                    *best = Some((dist, delta, guide));
                }
            }
        };

        if self.policy.enable_workspace_snap {
            try_x(
                &mut best_dx,
                workspace_rect.x - desired_bounds.x,
                SnapGuide {
                    edge: SnapEdgeKind::Left,
                    position: workspace_rect.x,
                    span_start: workspace_rect.y,
                    span_end: workspace_rect.bottom(),
                    target_kind: SnapTargetKind::WorkspaceEdge,
                    target_id: None,
                    distance_px: (workspace_rect.x - desired_bounds.x).abs(),
                },
            );
            try_x(
                &mut best_dx,
                workspace_rect.right() - desired_bounds.right(),
                SnapGuide {
                    edge: SnapEdgeKind::Right,
                    position: workspace_rect.right(),
                    span_start: workspace_rect.y,
                    span_end: workspace_rect.bottom(),
                    target_kind: SnapTargetKind::WorkspaceEdge,
                    target_id: None,
                    distance_px: (workspace_rect.right() - desired_bounds.right()).abs(),
                },
            );
            try_y(
                &mut best_dy,
                workspace_rect.y - desired_bounds.y,
                SnapGuide {
                    edge: SnapEdgeKind::Top,
                    position: workspace_rect.y,
                    span_start: workspace_rect.x,
                    span_end: workspace_rect.right(),
                    target_kind: SnapTargetKind::WorkspaceEdge,
                    target_id: None,
                    distance_px: (workspace_rect.y - desired_bounds.y).abs(),
                },
            );
            try_y(
                &mut best_dy,
                workspace_rect.bottom() - desired_bounds.bottom(),
                SnapGuide {
                    edge: SnapEdgeKind::Bottom,
                    position: workspace_rect.bottom(),
                    span_start: workspace_rect.x,
                    span_end: workspace_rect.right(),
                    target_kind: SnapTargetKind::WorkspaceEdge,
                    target_id: None,
                    distance_px: (workspace_rect.bottom() - desired_bounds.bottom()).abs(),
                },
            );
        }

        if self.policy.enable_monitor_snap {
            for monitor in self.monitors.values() {
                let ma = &monitor.work_area;
                let mid = Some(u64::from(monitor.id.0));
                try_x(
                    &mut best_dx,
                    ma.x - desired_bounds.x,
                    SnapGuide {
                        edge: SnapEdgeKind::Left,
                        position: ma.x,
                        span_start: ma.y,
                        span_end: ma.bottom(),
                        target_kind: SnapTargetKind::MonitorWorkArea,
                        target_id: mid,
                        distance_px: (ma.x - desired_bounds.x).abs(),
                    },
                );
                try_x(
                    &mut best_dx,
                    ma.right() - desired_bounds.right(),
                    SnapGuide {
                        edge: SnapEdgeKind::Right,
                        position: ma.right(),
                        span_start: ma.y,
                        span_end: ma.bottom(),
                        target_kind: SnapTargetKind::MonitorWorkArea,
                        target_id: mid,
                        distance_px: (ma.right() - desired_bounds.right()).abs(),
                    },
                );
                try_y(
                    &mut best_dy,
                    ma.y - desired_bounds.y,
                    SnapGuide {
                        edge: SnapEdgeKind::Top,
                        position: ma.y,
                        span_start: ma.x,
                        span_end: ma.right(),
                        target_kind: SnapTargetKind::MonitorWorkArea,
                        target_id: mid,
                        distance_px: (ma.y - desired_bounds.y).abs(),
                    },
                );
                try_y(
                    &mut best_dy,
                    ma.bottom() - desired_bounds.bottom(),
                    SnapGuide {
                        edge: SnapEdgeKind::Bottom,
                        position: ma.bottom(),
                        span_start: ma.x,
                        span_end: ma.right(),
                        target_kind: SnapTargetKind::MonitorWorkArea,
                        target_id: mid,
                        distance_px: (ma.bottom() - desired_bounds.bottom()).abs(),
                    },
                );
            }
        }

        if self.policy.enable_window_snap {
            for (pid, win) in &self.floating {
                if *pid == moving_panel || win.minimized {
                    continue;
                }
                let ob = &win.bounds;
                let span_y_start = desired_bounds.y.min(ob.y);
                let span_y_end = desired_bounds.bottom().max(ob.bottom());
                let span_x_start = desired_bounds.x.min(ob.x);
                let span_x_end = desired_bounds.right().max(ob.right());

                let candidates_x = [
                    (ob.x - desired_bounds.x, SnapEdgeKind::Left, ob.x),
                    (
                        ob.right() - desired_bounds.right(),
                        SnapEdgeKind::Right,
                        ob.right(),
                    ),
                    (
                        ob.right() + gap - desired_bounds.x,
                        SnapEdgeKind::Left,
                        ob.right() + gap,
                    ),
                    (
                        ob.x - gap - desired_bounds.right(),
                        SnapEdgeKind::Right,
                        ob.x - gap,
                    ),
                    (
                        ob.center_x() - desired_bounds.center_x(),
                        SnapEdgeKind::CenterX,
                        ob.center_x(),
                    ),
                ];
                for (delta, edge, pos) in candidates_x {
                    try_x(
                        &mut best_dx,
                        delta,
                        SnapGuide {
                            edge,
                            position: pos,
                            span_start: span_y_start,
                            span_end: span_y_end,
                            target_kind: SnapTargetKind::FloatingWindow,
                            target_id: Some(pid.0),
                            distance_px: delta.abs(),
                        },
                    );
                }

                let candidates_y = [
                    (ob.y - desired_bounds.y, SnapEdgeKind::Top, ob.y),
                    (
                        ob.bottom() - desired_bounds.bottom(),
                        SnapEdgeKind::Bottom,
                        ob.bottom(),
                    ),
                    (
                        ob.bottom() + gap - desired_bounds.y,
                        SnapEdgeKind::Top,
                        ob.bottom() + gap,
                    ),
                    (
                        ob.y - gap - desired_bounds.bottom(),
                        SnapEdgeKind::Bottom,
                        ob.y - gap,
                    ),
                    (
                        ob.center_y() - desired_bounds.center_y(),
                        SnapEdgeKind::CenterY,
                        ob.center_y(),
                    ),
                ];
                for (delta, edge, pos) in candidates_y {
                    try_y(
                        &mut best_dy,
                        delta,
                        SnapGuide {
                            edge,
                            position: pos,
                            span_start: span_x_start,
                            span_end: span_x_end,
                            target_kind: SnapTargetKind::FloatingWindow,
                            target_id: Some(pid.0),
                            distance_px: delta.abs(),
                        },
                    );
                }
            }
        }

        if self.policy.enable_divider_snap {
            let (_, dividers) = self.resolve_layout(workspace_rect)?;
            for div in dividers {
                match div.axis {
                    SplitAxis::Horizontal => {
                        let line_x = div.rect.center_x();
                        let candidates = [
                            (line_x - desired_bounds.x, SnapEdgeKind::Left),
                            (line_x - desired_bounds.right(), SnapEdgeKind::Right),
                        ];
                        for (delta, edge) in candidates {
                            try_x(
                                &mut best_dx,
                                delta,
                                SnapGuide {
                                    edge,
                                    position: line_x,
                                    span_start: div.rect.y,
                                    span_end: div.rect.bottom(),
                                    target_kind: SnapTargetKind::DockSplitDivider,
                                    target_id: Some(div.split_node_id.0),
                                    distance_px: delta.abs(),
                                },
                            );
                        }
                    }
                    SplitAxis::Vertical => {
                        let line_y = div.rect.center_y();
                        let candidates = [
                            (line_y - desired_bounds.y, SnapEdgeKind::Top),
                            (line_y - desired_bounds.bottom(), SnapEdgeKind::Bottom),
                        ];
                        for (delta, edge) in candidates {
                            try_y(
                                &mut best_dy,
                                delta,
                                SnapGuide {
                                    edge,
                                    position: line_y,
                                    span_start: div.rect.x,
                                    span_end: div.rect.right(),
                                    target_kind: SnapTargetKind::DockSplitDivider,
                                    target_id: Some(div.split_node_id.0),
                                    distance_px: delta.abs(),
                                },
                            );
                        }
                    }
                }
            }
        }

        if self.policy.enable_grid_snap {
            let step = self.policy.grid_step_px;
            if best_dx.is_none() {
                let gx = snap_to_grid(desired_bounds.x, step);
                let delta = gx - desired_bounds.x;
                try_x(
                    &mut best_dx,
                    delta,
                    SnapGuide {
                        edge: SnapEdgeKind::Left,
                        position: gx,
                        span_start: desired_bounds.y,
                        span_end: desired_bounds.bottom(),
                        target_kind: SnapTargetKind::GridLine,
                        target_id: None,
                        distance_px: delta.abs(),
                    },
                );
            }
            if best_dy.is_none() {
                let gy = snap_to_grid(desired_bounds.y, step);
                let delta = gy - desired_bounds.y;
                try_y(
                    &mut best_dy,
                    delta,
                    SnapGuide {
                        edge: SnapEdgeKind::Top,
                        position: gy,
                        span_start: desired_bounds.x,
                        span_end: desired_bounds.right(),
                        target_kind: SnapTargetKind::GridLine,
                        target_id: None,
                        distance_px: delta.abs(),
                    },
                );
            }
        }

        let mut guides = Vec::new();
        let dx = if let Some((_, d, g)) = best_dx {
            guides.push(g);
            d
        } else {
            0
        };
        let dy = if let Some((_, d, g)) = best_dy {
            guides.push(g);
            d
        } else {
            0
        };

        let snapped_bounds = Rect {
            x: desired_bounds.x.saturating_add(dx),
            y: desired_bounds.y.saturating_add(dy),
            width: desired_bounds.width,
            height: desired_bounds.height,
        };
        let dock_preview = self.hit_test_drop_target(
            workspace_rect,
            snapped_bounds.center_x(),
            snapped_bounds.center_y(),
        )?;

        Ok(SnapProposal {
            snapped_bounds,
            delta_x: dx,
            delta_y: dy,
            guides,
            dock_preview,
        })
    }

    pub fn move_floating_window(
        &mut self,
        panel_id: PanelId,
        desired_bounds: Rect,
        workspace_rect: Rect,
        snap_enabled: bool,
    ) -> Result<SnapProposal, DockLayoutError> {
        let desc = self
            .panels
            .get(&panel_id)
            .ok_or(DockLayoutError::PanelNotFound(panel_id))?;
        let constraints = desc.constraints;
        if !self.floating.contains_key(&panel_id) {
            return Err(DockLayoutError::PanelNotFound(panel_id));
        }
        let (cw, ch) = constraints.clamp_size(desired_bounds.width, desired_bounds.height);
        let sized = Rect::new(desired_bounds.x, desired_bounds.y, cw, ch)?;
        let mut proposal = if snap_enabled {
            self.compute_snap(panel_id, sized, workspace_rect)?
        } else {
            SnapProposal {
                snapped_bounds: sized,
                delta_x: 0,
                delta_y: 0,
                guides: Vec::new(),
                dock_preview: self.hit_test_drop_target(
                    workspace_rect,
                    sized.center_x(),
                    sized.center_y(),
                )?,
            }
        };
        let monitor = self
            .find_best_monitor_for_rect(&proposal.snapped_bounds)?
            .clone();
        proposal.snapped_bounds = proposal
            .snapped_bounds
            .clamp_to_work_area(&monitor.work_area, self.policy.keep_titlebar_visible_px);
        if let Some(w) = self.floating.get_mut(&panel_id) {
            w.bounds = proposal.snapped_bounds;
            w.monitor_id = monitor.id;
            w.maximized = false;
            w.restore_bounds = None;
        }
        self.bump_revision();
        Ok(proposal)
    }

    pub fn resolve_layout(
        &self,
        workspace_rect: Rect,
    ) -> Result<(BTreeMap<NodeId, ResolvedRect>, Vec<DividerGeometry>), DockLayoutError> {
        if !workspace_rect.is_valid() {
            return Err(DockLayoutError::InvalidRect("工作区矩形无效".to_string()));
        }
        let mut rects = BTreeMap::new();
        let mut dividers = Vec::new();
        if let Some(root) = &self.root {
            resolve_node_recursive(root, workspace_rect, 1, &mut rects, &mut dividers);
        }
        Ok((rects, dividers))
    }

    pub fn hit_test_drop_target(
        &self,
        workspace_rect: Rect,
        px: i32,
        py: i32,
    ) -> Result<Option<DockDropTarget>, DockLayoutError> {
        let (rects, _) = self.resolve_layout(workspace_rect)?;
        for resolved in rects.values() {
            if resolved.rect.contains_point(px, py) {
                let r = resolved.rect;
                let rel_x = (px - r.x) * 100 / r.width.max(1);
                let rel_y = (py - r.y) * 100 / r.height.max(1);
                let (zone, preview_rect) = if rel_x < 25 {
                    (
                        DockZone::Left,
                        Rect {
                            x: r.x,
                            y: r.y,
                            width: (r.width / 2).max(1),
                            height: r.height,
                        },
                    )
                } else if rel_x > 75 {
                    let half = (r.width / 2).max(1);
                    (
                        DockZone::Right,
                        Rect {
                            x: r.right() - half,
                            y: r.y,
                            width: half,
                            height: r.height,
                        },
                    )
                } else if rel_y < 25 {
                    (
                        DockZone::Top,
                        Rect {
                            x: r.x,
                            y: r.y,
                            width: r.width,
                            height: (r.height / 2).max(1),
                        },
                    )
                } else if rel_y > 75 {
                    let half = (r.height / 2).max(1);
                    (
                        DockZone::Bottom,
                        Rect {
                            x: r.x,
                            y: r.bottom() - half,
                            width: r.width,
                            height: half,
                        },
                    )
                } else {
                    (DockZone::Tab, r)
                };
                return Ok(Some(DockDropTarget {
                    target_leaf: resolved.node_id,
                    zone,
                    preview_rect,
                }));
            }
        }
        Ok(None)
    }

    pub fn reconcile_monitors(&mut self) {
        let fallback = match self.primary_monitor() {
            Ok(m) => m.clone(),
            Err(_) => return,
        };
        let keep_vis = self.policy.keep_titlebar_visible_px;
        let monitor_map = self.monitors.clone();
        for win in self.floating.values_mut() {
            let target_monitor = monitor_map.get(&win.monitor_id).unwrap_or(&fallback);
            win.monitor_id = target_monitor.id;
            win.bounds = win
                .bounds
                .clamp_to_work_area(&target_monitor.work_area, keep_vis);
        }
    }

    pub fn snapshot(&self) -> LayoutSnapshot {
        let checksum = compute_snapshot_checksum(
            &self.root,
            &self.floating,
            &self.panels,
            LayoutRevision(self.revision),
            self.next_node_id,
        );
        LayoutSnapshot {
            root: self.root.clone(),
            floating: self.floating.clone(),
            panels: self.panels.clone(),
            revision: LayoutRevision(self.revision),
            next_node_id: self.next_node_id,
            checksum,
        }
    }

    pub fn restore_snapshot(&mut self, snap: &LayoutSnapshot) -> Result<(), DockLayoutError> {
        let actual = compute_snapshot_checksum(
            &snap.root,
            &snap.floating,
            &snap.panels,
            snap.revision,
            snap.next_node_id,
        );
        if actual != snap.checksum {
            return Err(DockLayoutError::SnapshotChecksumMismatch {
                expected: snap.checksum,
                actual,
            });
        }
        self.root = snap.root.clone();
        self.floating = snap.floating.clone();
        self.panels = snap.panels.clone();
        self.revision = snap.revision.0;
        self.next_node_id = snap.next_node_id;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<LayoutRevision, DockLayoutError> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or_else(|| DockLayoutError::InvalidState("没有可撤销的历史记录".to_string()))?;
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.root = prev.root;
        self.floating = prev.floating;
        self.panels = prev.panels;
        self.revision = prev.revision.0;
        self.next_node_id = prev.next_node_id;
        Ok(LayoutRevision(self.revision))
    }

    pub fn redo(&mut self) -> Result<LayoutRevision, DockLayoutError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or_else(|| DockLayoutError::InvalidState("没有可重做的历史记录".to_string()))?;
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.root = next.root;
        self.floating = next.floating;
        self.panels = next.panels;
        self.revision = next.revision.0;
        self.next_node_id = next.next_node_id;
        Ok(LayoutRevision(self.revision))
    }

    pub fn compute_checksum(&self) -> u64 {
        compute_snapshot_checksum(
            &self.root,
            &self.floating,
            &self.panels,
            LayoutRevision(self.revision),
            self.next_node_id,
        )
    }

    pub fn audit(&self, workspace_rect: Rect) -> Result<LayoutAuditReport, DockLayoutError> {
        let (rects, _) = self.resolve_layout(workspace_rect)?;
        let mut docked_list = Vec::new();
        if let Some(root) = &self.root {
            root.collect_panels(&mut docked_list);
        }
        let mut seen = BTreeSet::new();
        let mut duplicates = Vec::new();
        let mut orphans = Vec::new();
        for pid in &docked_list {
            if !seen.insert(*pid) {
                duplicates.push(*pid);
            }
            if !self.panels.contains_key(pid) {
                orphans.push(*pid);
            }
        }
        for pid in self.floating.keys() {
            if !seen.insert(*pid) {
                duplicates.push(*pid);
            }
            if !self.panels.contains_key(pid) {
                orphans.push(*pid);
            }
        }
        let mut constraint_violations = Vec::new();
        let mut offscreen_windows = Vec::new();
        let mut warnings = Vec::new();
        for resolved in rects.values() {
            if let Some(active) = resolved.active_panel
                && let Some(desc) = self.panels.get(&active)
                && !desc.constraints.is_satisfied_by(&resolved.rect)
            {
                constraint_violations.push(format!(
                    "停靠面板 {}（{}）当前尺寸 {}x{} 不满足约束",
                    active.0, desc.title, resolved.rect.width, resolved.rect.height
                ));
            }
            if resolved.tabs.len() > self.policy.max_tabs_per_leaf {
                warnings.push(format!(
                    "叶节点 {} 标签页数 {} 超过建议上限 {}",
                    resolved.node_id.0,
                    resolved.tabs.len(),
                    self.policy.max_tabs_per_leaf
                ));
            }
        }
        for (pid, win) in &self.floating {
            if let Some(desc) = self.panels.get(pid)
                && !desc.constraints.is_satisfied_by(&win.bounds)
            {
                constraint_violations.push(format!(
                    "浮动窗口 {}（{}）当前尺寸 {}x{} 不满足约束",
                    pid.0, desc.title, win.bounds.width, win.bounds.height
                ));
            }
            let on_any = self
                .monitors
                .values()
                .any(|m| m.work_area.intersects(&win.bounds));
            if !on_any {
                offscreen_windows.push(*pid);
            }
        }
        let max_depth = self.root.as_ref().map(|r| r.max_depth()).unwrap_or(0);
        if max_depth > self.policy.max_dock_depth {
            warnings.push(format!(
                "停靠树深度 {max_depth} 超过上限 {}",
                self.policy.max_dock_depth
            ));
        }
        let leaf_count = self.root.as_ref().map(|r| r.leaf_count()).unwrap_or(0);
        let split_count = self.root.as_ref().map(|r| r.split_count()).unwrap_or(0);
        let is_valid = duplicates.is_empty() && orphans.is_empty() && offscreen_windows.is_empty();
        Ok(LayoutAuditReport {
            is_valid,
            total_panels: self.panels.len(),
            docked_panels: docked_list.len(),
            floating_panels: self.floating.len(),
            leaf_count,
            split_count,
            max_depth,
            orphan_panels: orphans,
            duplicate_panels: duplicates,
            constraint_violations,
            offscreen_windows,
            checksum: self.compute_checksum(),
            warnings,
        })
    }

    pub fn render_summary_zh(&self, workspace_rect: Rect) -> Result<String, DockLayoutError> {
        let report = self.audit(workspace_rect)?;
        Ok(format!(
            "布局修订={} 有效={} 面板总数={} 停靠={} 浮动={} 叶节点={} 分割节点={} 最大深度={} 越界窗口={} 重复={} 孤立={} 校验和={:#x}",
            self.revision,
            if report.is_valid { "是" } else { "否" },
            report.total_panels,
            report.docked_panels,
            report.floating_panels,
            report.leaf_count,
            report.split_count,
            report.max_depth,
            report.offscreen_windows.len(),
            report.duplicate_panels.len(),
            report.orphan_panels.len(),
            report.checksum
        ))
    }

    fn alloc_node_id(&mut self) -> NodeId {
        let id = self.next_node_id;
        self.next_node_id = self.next_node_id.saturating_add(1);
        NodeId(id)
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn push_undo(&mut self) {
        let snap = self.snapshot();
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    fn restore_last_undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.root = prev.root;
            self.floating = prev.floating;
            self.panels = prev.panels;
            self.revision = prev.revision.0;
            self.next_node_id = prev.next_node_id;
        }
    }

    fn detach_panel_internal(&mut self, panel_id: PanelId) {
        self.floating.remove(&panel_id);
        if let Some(root) = self.root.take() {
            self.root = remove_panel_from_tree(root, panel_id);
        }
    }

    fn find_best_monitor_for_rect(&self, rect: &Rect) -> Result<&MonitorInfo, DockLayoutError> {
        let mut best: Option<(i64, &MonitorInfo)> = None;
        for m in self.monitors.values() {
            let area = m
                .work_area
                .intersection(rect)
                .map(|i| i64::from(i.width) * i64::from(i.height))
                .unwrap_or(0);
            if area > 0 {
                let replace = match best {
                    None => true,
                    Some((prev_area, _)) => area > prev_area,
                };
                if replace {
                    best = Some((area, m));
                }
            }
        }
        if let Some((_, m)) = best {
            return Ok(m);
        }
        self.primary_monitor()
    }
}

fn snap_to_grid(value: i32, step: i32) -> i32 {
    if step <= 0 {
        return value;
    }
    let rem = value.rem_euclid(step);
    if rem * 2 >= step {
        value.saturating_add(step - rem)
    } else {
        value.saturating_sub(rem)
    }
}

fn find_first_leaf_id(node: &DockNode) -> Option<NodeId> {
    match node {
        DockNode::Leaf { id, .. } => Some(*id),
        DockNode::Split { first, second, .. } => {
            find_first_leaf_id(first).or_else(|| find_first_leaf_id(second))
        }
    }
}

fn find_node_mut(node: &mut DockNode, target: NodeId) -> Option<&mut DockNode> {
    if node.node_id() == target {
        return Some(node);
    }
    match node {
        DockNode::Leaf { .. } => None,
        DockNode::Split { first, second, .. } => {
            find_node_mut(first, target).or_else(|| find_node_mut(second, target))
        }
    }
}

fn remove_panel_from_tree(node: DockNode, target: PanelId) -> Option<DockNode> {
    match node {
        DockNode::Leaf {
            id,
            mut tabs,
            active_tab,
        } => {
            if let Some(pos) = tabs.iter().position(|p| *p == target) {
                tabs.remove(pos);
                if tabs.is_empty() {
                    return None;
                }
                let next_active = if active_tab >= tabs.len() {
                    tabs.len() - 1
                } else {
                    active_tab
                };
                Some(DockNode::Leaf {
                    id,
                    tabs,
                    active_tab: next_active,
                })
            } else {
                Some(DockNode::Leaf {
                    id,
                    tabs,
                    active_tab,
                })
            }
        }
        DockNode::Split {
            id,
            axis,
            ratio_bps,
            first,
            second,
            divider_thickness,
        } => {
            let new_first = remove_panel_from_tree(*first, target);
            let new_second = remove_panel_from_tree(*second, target);
            match (new_first, new_second) {
                (None, None) => None,
                (Some(f), None) => Some(f),
                (None, Some(s)) => Some(s),
                (Some(f), Some(s)) => Some(DockNode::Split {
                    id,
                    axis,
                    ratio_bps,
                    first: Box::new(f),
                    second: Box::new(s),
                    divider_thickness,
                }),
            }
        }
    }
}

fn insert_into_dock_node(
    slot: Option<&mut DockNode>,
    target_id: NodeId,
    panel_id: PanelId,
    zone: DockZone,
    depth: usize,
    policy: &SnapPolicy,
    next_node_id: &mut u64,
) -> Result<NodeId, DockLayoutError> {
    let node = slot.ok_or(DockLayoutError::NodeNotFound(target_id))?;
    if node.node_id() == target_id {
        match zone {
            DockZone::Tab | DockZone::Center => match node {
                DockNode::Leaf {
                    id,
                    tabs,
                    active_tab,
                } => {
                    if tabs.len() >= policy.max_tabs_per_leaf {
                        return Err(DockLayoutError::MaxTabsExceeded {
                            node_id: *id,
                            limit: policy.max_tabs_per_leaf,
                        });
                    }
                    tabs.push(panel_id);
                    *active_tab = tabs.len() - 1;
                    return Ok(*id);
                }
                DockNode::Split { first, .. } => {
                    let first_leaf = find_first_leaf_id(first)
                        .ok_or(DockLayoutError::NodeNotFound(target_id))?;
                    return insert_into_dock_node(
                        Some(first.as_mut()),
                        first_leaf,
                        panel_id,
                        DockZone::Tab,
                        depth + 1,
                        policy,
                        next_node_id,
                    );
                }
            },
            DockZone::Left | DockZone::Right | DockZone::Top | DockZone::Bottom => {
                if depth >= policy.max_dock_depth {
                    return Err(DockLayoutError::MaxDepthExceeded {
                        current: depth + 1,
                        limit: policy.max_dock_depth,
                    });
                }
                let leaf_id = NodeId(*next_node_id);
                *next_node_id = next_node_id.saturating_add(1);
                let split_id = NodeId(*next_node_id);
                *next_node_id = next_node_id.saturating_add(1);

                let new_leaf = DockNode::Leaf {
                    id: leaf_id,
                    tabs: vec![panel_id],
                    active_tab: 0,
                };
                let old_node = std::mem::replace(
                    node,
                    DockNode::Leaf {
                        id: NodeId(0),
                        tabs: Vec::new(),
                        active_tab: 0,
                    },
                );
                let (axis, first, second) = match zone {
                    DockZone::Left => (SplitAxis::Horizontal, new_leaf, old_node),
                    DockZone::Right => (SplitAxis::Horizontal, old_node, new_leaf),
                    DockZone::Top => (SplitAxis::Vertical, new_leaf, old_node),
                    DockZone::Bottom => (SplitAxis::Vertical, old_node, new_leaf),
                    DockZone::Center | DockZone::Tab => (SplitAxis::Horizontal, old_node, new_leaf),
                };
                *node = DockNode::Split {
                    id: split_id,
                    axis,
                    ratio_bps: 5000,
                    first: Box::new(first),
                    second: Box::new(second),
                    divider_thickness: policy.divider_thickness_px,
                };
                return Ok(leaf_id);
            }
        }
    }
    match node {
        DockNode::Leaf { .. } => Err(DockLayoutError::NodeNotFound(target_id)),
        DockNode::Split { first, second, .. } => {
            if first.node_depth(target_id, depth + 1).is_some() {
                insert_into_dock_node(
                    Some(first.as_mut()),
                    target_id,
                    panel_id,
                    zone,
                    depth + 1,
                    policy,
                    next_node_id,
                )
            } else {
                insert_into_dock_node(
                    Some(second.as_mut()),
                    target_id,
                    panel_id,
                    zone,
                    depth + 1,
                    policy,
                    next_node_id,
                )
            }
        }
    }
}

fn resolve_node_recursive(
    node: &DockNode,
    rect: Rect,
    depth: usize,
    out_rects: &mut BTreeMap<NodeId, ResolvedRect>,
    out_dividers: &mut Vec<DividerGeometry>,
) {
    match node {
        DockNode::Leaf {
            id,
            tabs,
            active_tab,
        } => {
            let active_panel = tabs
                .get(*active_tab)
                .copied()
                .or_else(|| tabs.first().copied());
            out_rects.insert(
                *id,
                ResolvedRect {
                    node_id: *id,
                    rect,
                    tabs: tabs.clone(),
                    active_panel,
                    depth,
                },
            );
        }
        DockNode::Split {
            id,
            axis,
            ratio_bps,
            first,
            second,
            divider_thickness,
        } => {
            let div = (*divider_thickness).max(0);
            match axis {
                SplitAxis::Horizontal => {
                    let avail = (rect.width - div).max(2);
                    let first_w = ((i64::from(avail) * i64::from(*ratio_bps)) / 10000)
                        .clamp(1, i64::from(avail - 1)) as i32;
                    let second_w = avail - first_w;
                    let r1 = Rect {
                        x: rect.x,
                        y: rect.y,
                        width: first_w,
                        height: rect.height,
                    };
                    let drect = Rect {
                        x: rect.x + first_w,
                        y: rect.y,
                        width: div.max(1),
                        height: rect.height,
                    };
                    let r2 = Rect {
                        x: rect.x + first_w + div,
                        y: rect.y,
                        width: second_w,
                        height: rect.height,
                    };
                    out_dividers.push(DividerGeometry {
                        split_node_id: *id,
                        axis: *axis,
                        rect: drect,
                        ratio_bps: *ratio_bps,
                        depth,
                    });
                    resolve_node_recursive(first, r1, depth + 1, out_rects, out_dividers);
                    resolve_node_recursive(second, r2, depth + 1, out_rects, out_dividers);
                }
                SplitAxis::Vertical => {
                    let avail = (rect.height - div).max(2);
                    let first_h = ((i64::from(avail) * i64::from(*ratio_bps)) / 10000)
                        .clamp(1, i64::from(avail - 1)) as i32;
                    let second_h = avail - first_h;
                    let r1 = Rect {
                        x: rect.x,
                        y: rect.y,
                        width: rect.width,
                        height: first_h,
                    };
                    let drect = Rect {
                        x: rect.x,
                        y: rect.y + first_h,
                        width: rect.width,
                        height: div.max(1),
                    };
                    let r2 = Rect {
                        x: rect.x,
                        y: rect.y + first_h + div,
                        width: rect.width,
                        height: second_h,
                    };
                    out_dividers.push(DividerGeometry {
                        split_node_id: *id,
                        axis: *axis,
                        rect: drect,
                        ratio_bps: *ratio_bps,
                        depth,
                    });
                    resolve_node_recursive(first, r1, depth + 1, out_rects, out_dividers);
                    resolve_node_recursive(second, r2, depth + 1, out_rects, out_dividers);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
