use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AccessibilityNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformBackend {
    AriaWeb,
    WindowsUia,
    MacOsAx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SemanticRole {
    ApplicationWindow,
    LandmarkToolbar,
    LandmarkTrackList,
    LandmarkTimeline,
    LandmarkMixer,
    LandmarkInspector,
    LandmarkTransport,
    DialogModal,
    Group,
    Region,
    TrackHeader,
    MixerChannelStrip,
    FaderSlider,
    RotaryKnob,
    ToggleButton,
    ActionButton,
    MenuItem,
    TabItem,
    TextInput,
    MeterReadout,
    TimelineClip,
    AutomationPoint,
    StatusLiveRegion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformRoleMapping {
    pub aria_role: &'static str,
    pub uia_control_type: &'static str,
    pub ax_role: &'static str,
    pub ax_subrole: Option<&'static str>,
}

impl SemanticRole {
    pub fn platform_mapping(self) -> PlatformRoleMapping {
        match self {
            Self::ApplicationWindow => PlatformRoleMapping {
                aria_role: "application",
                uia_control_type: "Window",
                ax_role: "AXWindow",
                ax_subrole: Some("AXStandardWindow"),
            },
            Self::LandmarkToolbar => PlatformRoleMapping {
                aria_role: "toolbar",
                uia_control_type: "ToolBar",
                ax_role: "AXToolbar",
                ax_subrole: None,
            },
            Self::LandmarkTrackList => PlatformRoleMapping {
                aria_role: "region",
                uia_control_type: "List",
                ax_role: "AXGroup",
                ax_subrole: Some("AXLandmarkRegion"),
            },
            Self::LandmarkTimeline => PlatformRoleMapping {
                aria_role: "region",
                uia_control_type: "Pane",
                ax_role: "AXGroup",
                ax_subrole: Some("AXLandmarkRegion"),
            },
            Self::LandmarkMixer => PlatformRoleMapping {
                aria_role: "region",
                uia_control_type: "Pane",
                ax_role: "AXGroup",
                ax_subrole: Some("AXLandmarkRegion"),
            },
            Self::LandmarkInspector => PlatformRoleMapping {
                aria_role: "complementary",
                uia_control_type: "Pane",
                ax_role: "AXGroup",
                ax_subrole: Some("AXLandmarkComplementary"),
            },
            Self::LandmarkTransport => PlatformRoleMapping {
                aria_role: "toolbar",
                uia_control_type: "ToolBar",
                ax_role: "AXToolbar",
                ax_subrole: Some("AXLandmarkBanner"),
            },
            Self::DialogModal => PlatformRoleMapping {
                aria_role: "dialog",
                uia_control_type: "Window",
                ax_role: "AXSheet",
                ax_subrole: Some("AXDialog"),
            },
            Self::Group => PlatformRoleMapping {
                aria_role: "group",
                uia_control_type: "Group",
                ax_role: "AXGroup",
                ax_subrole: None,
            },
            Self::Region => PlatformRoleMapping {
                aria_role: "region",
                uia_control_type: "Pane",
                ax_role: "AXGroup",
                ax_subrole: Some("AXLandmarkRegion"),
            },
            Self::TrackHeader => PlatformRoleMapping {
                aria_role: "listitem",
                uia_control_type: "ListItem",
                ax_role: "AXGroup",
                ax_subrole: Some("AXTrackHeader"),
            },
            Self::MixerChannelStrip => PlatformRoleMapping {
                aria_role: "group",
                uia_control_type: "Group",
                ax_role: "AXGroup",
                ax_subrole: Some("AXChannelStrip"),
            },
            Self::FaderSlider => PlatformRoleMapping {
                aria_role: "slider",
                uia_control_type: "Slider",
                ax_role: "AXSlider",
                ax_subrole: None,
            },
            Self::RotaryKnob => PlatformRoleMapping {
                aria_role: "slider",
                uia_control_type: "Slider",
                ax_role: "AXSlider",
                ax_subrole: Some("AXRotaryKnob"),
            },
            Self::ToggleButton => PlatformRoleMapping {
                aria_role: "button",
                uia_control_type: "Button",
                ax_role: "AXCheckBox",
                ax_subrole: Some("AXToggle"),
            },
            Self::ActionButton => PlatformRoleMapping {
                aria_role: "button",
                uia_control_type: "Button",
                ax_role: "AXButton",
                ax_subrole: None,
            },
            Self::MenuItem => PlatformRoleMapping {
                aria_role: "menuitem",
                uia_control_type: "MenuItem",
                ax_role: "AXMenuItem",
                ax_subrole: None,
            },
            Self::TabItem => PlatformRoleMapping {
                aria_role: "tab",
                uia_control_type: "TabItem",
                ax_role: "AXRadioButton",
                ax_subrole: Some("AXTabButton"),
            },
            Self::TextInput => PlatformRoleMapping {
                aria_role: "textbox",
                uia_control_type: "Edit",
                ax_role: "AXTextField",
                ax_subrole: None,
            },
            Self::MeterReadout => PlatformRoleMapping {
                aria_role: "meter",
                uia_control_type: "ProgressBar",
                ax_role: "AXLevelIndicator",
                ax_subrole: Some("AXMeter"),
            },
            Self::TimelineClip => PlatformRoleMapping {
                aria_role: "option",
                uia_control_type: "DataItem",
                ax_role: "AXGroup",
                ax_subrole: Some("AXTimelineClip"),
            },
            Self::AutomationPoint => PlatformRoleMapping {
                aria_role: "slider",
                uia_control_type: "Thumb",
                ax_role: "AXValueIndicator",
                ax_subrole: Some("AXAutomationPoint"),
            },
            Self::StatusLiveRegion => PlatformRoleMapping {
                aria_role: "status",
                uia_control_type: "Text",
                ax_role: "AXStaticText",
                ax_subrole: Some("AXLiveRegion"),
            },
        }
    }

    pub fn is_landmark(self) -> bool {
        matches!(
            self,
            Self::LandmarkToolbar
                | Self::LandmarkTrackList
                | Self::LandmarkTimeline
                | Self::LandmarkMixer
                | Self::LandmarkInspector
                | Self::LandmarkTransport
        )
    }

    pub fn requires_accessible_name(self) -> bool {
        !matches!(self, Self::Group | Self::Region | Self::StatusLiveRegion)
    }

    pub fn localized_label_zh(self) -> &'static str {
        match self {
            Self::ApplicationWindow => "应用窗口",
            Self::LandmarkToolbar => "工具栏",
            Self::LandmarkTrackList => "音轨列表区",
            Self::LandmarkTimeline => "时间轴区",
            Self::LandmarkMixer => "混音台区",
            Self::LandmarkInspector => "属性检查器区",
            Self::LandmarkTransport => "走带控制区",
            Self::DialogModal => "模态对话框",
            Self::Group => "控件组",
            Self::Region => "区域",
            Self::TrackHeader => "音轨头",
            Self::MixerChannelStrip => "混音通道条",
            Self::FaderSlider => "推子滑块",
            Self::RotaryKnob => "旋钮",
            Self::ToggleButton => "切换按钮",
            Self::ActionButton => "按钮",
            Self::MenuItem => "菜单项",
            Self::TabItem => "标签页",
            Self::TextInput => "文本输入框",
            Self::MeterReadout => "电平表",
            Self::TimelineClip => "时间轴片段",
            Self::AutomationPoint => "自动化节点",
            Self::StatusLiveRegion => "状态播报区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LiveRegionPoliteness {
    Off,
    Polite,
    Assertive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FocusabilityPolicy {
    NonFocusable,
    ProgrammaticOnly,
    TabRing,
    RovingTabIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl NodeBounds {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn center(self) -> (i64, i64) {
        let cx = i64::from(self.x) + i64::from(self.width) / 2;
        let cy = i64::from(self.y) + i64::from(self.height) / 2;
        (cx, cy)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueRangeSpec {
    pub min_milli: i64,
    pub max_milli: i64,
    pub current_milli: i64,
    pub step_milli: i64,
    pub unit_label: String,
    pub formatted_text: String,
}

impl ValueRangeSpec {
    pub fn new(
        min_milli: i64,
        max_milli: i64,
        current_milli: i64,
        step_milli: i64,
        unit_label: impl Into<String>,
        formatted_text: impl Into<String>,
    ) -> Result<Self, AccessibilityError> {
        if min_milli > max_milli {
            return Err(AccessibilityError::InvalidValueRange {
                min_milli,
                max_milli,
            });
        }
        if step_milli <= 0 {
            return Err(AccessibilityError::InvalidValueStep { step_milli });
        }
        if current_milli < min_milli || current_milli > max_milli {
            return Err(AccessibilityError::ValueOutOfRange {
                current_milli,
                min_milli,
                max_milli,
            });
        }
        Ok(Self {
            min_milli,
            max_milli,
            current_milli,
            step_milli,
            unit_label: unit_label.into(),
            formatted_text: formatted_text.into(),
        })
    }

    pub fn step_clamped(&mut self, delta_steps: i64) -> i64 {
        let delta = delta_steps.saturating_mul(self.step_milli);
        let next = self
            .current_milli
            .saturating_add(delta)
            .clamp(self.min_milli, self.max_milli);
        self.current_milli = next;
        let whole = next / 1000;
        let frac = (next % 1000).abs() / 100;
        if self.unit_label.is_empty() {
            self.formatted_text = format!("{whole}.{frac}");
        } else {
            self.formatted_text = format!("{whole}.{frac} {}", self.unit_label);
        }
        next
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NodeStateFlags {
    pub disabled: bool,
    pub hidden: bool,
    pub expanded: Option<bool>,
    pub checked: Option<bool>,
    pub selected: bool,
    pub pressed: Option<bool>,
    pub busy: bool,
    pub read_only: bool,
    pub modal: bool,
    pub invalid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticNode {
    pub id: AccessibilityNodeId,
    pub parent: Option<AccessibilityNodeId>,
    pub children: Vec<AccessibilityNodeId>,
    pub role: SemanticRole,
    pub name: String,
    pub description: String,
    pub shortcut_hint: Option<String>,
    pub bounds: NodeBounds,
    pub focusability: FocusabilityPolicy,
    pub tab_order: i32,
    pub live_politeness: LiveRegionPoliteness,
    pub value: Option<ValueRangeSpec>,
    pub state: NodeStateFlags,
    pub labelled_by: Vec<AccessibilityNodeId>,
    pub described_by: Vec<AccessibilityNodeId>,
    pub controls: Vec<AccessibilityNodeId>,
}

impl SemanticNode {
    pub fn new(
        id: AccessibilityNodeId,
        role: SemanticRole,
        name: impl Into<String>,
        bounds: NodeBounds,
        focusability: FocusabilityPolicy,
    ) -> Self {
        Self {
            id,
            parent: None,
            children: Vec::new(),
            role,
            name: name.into(),
            description: String::new(),
            shortcut_hint: None,
            bounds,
            focusability,
            tab_order: 0,
            live_politeness: LiveRegionPoliteness::Off,
            value: None,
            state: NodeStateFlags::default(),
            labelled_by: Vec::new(),
            described_by: Vec::new(),
            controls: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessibilityError {
    DuplicateNodeId(AccessibilityNodeId),
    NodeNotFound(AccessibilityNodeId),
    ParentNotFound(AccessibilityNodeId),
    CannotRemoveRoot(AccessibilityNodeId),
    NodeNotFocusable(AccessibilityNodeId),
    NodeOutsideActiveModalScope {
        target: AccessibilityNodeId,
        modal_root: AccessibilityNodeId,
    },
    NoFocusableNodeInScope(AccessibilityNodeId),
    NoLandmarkInScope(AccessibilityNodeId),
    ModalStackEmpty,
    NodeNotModal(AccessibilityNodeId),
    NodeHasNoValueSpec(AccessibilityNodeId),
    InvalidValueRange {
        min_milli: i64,
        max_milli: i64,
    },
    InvalidValueStep {
        step_milli: i64,
    },
    ValueOutOfRange {
        current_milli: i64,
        min_milli: i64,
        max_milli: i64,
    },
    EmptyAnnouncementText,
    InvalidQueueCapacity,
}

impl fmt::Display for AccessibilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNodeId(id) => {
                write!(f, "无障碍语义节点编号 {} 已存在，禁止重复注册", id.0)
            }
            Self::NodeNotFound(id) => write!(f, "未找到编号为 {} 的无障碍语义节点", id.0),
            Self::ParentNotFound(id) => write!(f, "未找到编号为 {} 的父级无障碍节点", id.0),
            Self::CannotRemoveRoot(id) => {
                write!(f, "禁止移除无障碍语义树根节点 {}", id.0)
            }
            Self::NodeNotFocusable(id) => {
                write!(
                    f,
                    "节点 {} 当前不可接收键盘焦点（已禁用、隐藏或非可聚焦控件）",
                    id.0
                )
            }
            Self::NodeOutsideActiveModalScope { target, modal_root } => write!(
                f,
                "节点 {} 位于当前模态焦点陷阱 {} 作用域之外，禁止跨出聚焦",
                target.0, modal_root.0
            ),
            Self::NoFocusableNodeInScope(scope) => {
                write!(f, "当前作用域 {} 内不存在可聚焦节点", scope.0)
            }
            Self::NoLandmarkInScope(scope) => {
                write!(f, "当前作用域 {} 内不存在可导航地标区域", scope.0)
            }
            Self::ModalStackEmpty => write!(f, "当前不存在活动中的模态对话框焦点陷阱"),
            Self::NodeNotModal(id) => {
                write!(
                    f,
                    "节点 {} 未声明为模态对话框，无法压入模态焦点陷阱栈",
                    id.0
                )
            }
            Self::NodeHasNoValueSpec(id) => {
                write!(f, "节点 {} 未绑定连续数值规格，无法执行步进调节", id.0)
            }
            Self::InvalidValueRange {
                min_milli,
                max_milli,
            } => write!(
                f,
                "无障碍数值范围非法：最小值 {} 大于最大值 {}",
                min_milli, max_milli
            ),
            Self::InvalidValueStep { step_milli } => {
                write!(f, "无障碍数值步长必须大于零，当前为 {}", step_milli)
            }
            Self::ValueOutOfRange {
                current_milli,
                min_milli,
                max_milli,
            } => write!(
                f,
                "无障碍当前值 {} 超出允许区间 [{}, {}]",
                current_milli, min_milli, max_milli
            ),
            Self::EmptyAnnouncementText => write!(f, "语音播报文本不能为空"),
            Self::InvalidQueueCapacity => write!(f, "语音播报队列最大深度必须大于零"),
        }
    }
}

impl std::error::Error for AccessibilityError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeAuditIssue {
    MissingAccessibleName(AccessibilityNodeId),
    DanglingRelationTarget {
        source: AccessibilityNodeId,
        relation: &'static str,
        target: AccessibilityNodeId,
    },
    InvalidValueRange(AccessibilityNodeId),
    ParentChildMismatch {
        parent: AccessibilityNodeId,
        child: AccessibilityNodeId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeAuditReport {
    pub node_count: usize,
    pub focusable_count: usize,
    pub landmark_count: usize,
    pub issues: Vec<TreeAuditIssue>,
}

impl TreeAuditReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformNodeProjection {
    pub id: AccessibilityNodeId,
    pub backend: PlatformBackend,
    pub platform_role: &'static str,
    pub platform_subrole: Option<&'static str>,
    pub resolved_name: String,
    pub resolved_description: String,
    pub value_text: Option<String>,
    pub live_attribute: &'static str,
    pub state_tokens: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticTreePatch {
    pub revision: u64,
    pub dirty_nodes: Vec<AccessibilityNodeId>,
    pub active_focus: Option<AccessibilityNodeId>,
    pub active_modal: Option<AccessibilityNodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusDirection {
    Forward,
    Backward,
    Home,
    End,
    SpatialUp,
    SpatialDown,
    SpatialLeft,
    SpatialRight,
    NextLandmark,
    PrevLandmark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusTraversalConfig {
    pub wrap_around: bool,
    pub respect_modal_trap: bool,
    pub skip_disabled: bool,
    pub skip_hidden: bool,
    pub roving_group_entry_restores_last: bool,
}

impl Default for FocusTraversalConfig {
    fn default() -> Self {
        Self {
            wrap_around: true,
            respect_modal_trap: true,
            skip_disabled: true,
            skip_hidden: true,
            roving_group_entry_restores_last: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusMoveOutcome {
    pub previous: Option<AccessibilityNodeId>,
    pub current: AccessibilityNodeId,
    pub wrapped: bool,
    pub crossed_landmark: Option<AccessibilityNodeId>,
    pub scope_root: AccessibilityNodeId,
}

#[derive(Debug, Clone)]
pub struct SemanticTreeEngine {
    root_id: AccessibilityNodeId,
    nodes: BTreeMap<AccessibilityNodeId, SemanticNode>,
    modal_stack: Vec<(AccessibilityNodeId, Option<AccessibilityNodeId>)>,
    active_focus: Option<AccessibilityNodeId>,
    roving_active_descendants: BTreeMap<AccessibilityNodeId, AccessibilityNodeId>,
    dirty_nodes: BTreeSet<AccessibilityNodeId>,
    revision: u64,
}

impl SemanticTreeEngine {
    pub fn new(mut root: SemanticNode) -> Self {
        let root_id = root.id;
        root.parent = None;
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, root);
        let mut dirty_nodes = BTreeSet::new();
        dirty_nodes.insert(root_id);
        Self {
            root_id,
            nodes,
            modal_stack: Vec::new(),
            active_focus: None,
            roving_active_descendants: BTreeMap::new(),
            dirty_nodes,
            revision: 1,
        }
    }

    pub fn root_id(&self) -> AccessibilityNodeId {
        self.root_id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_focus(&self) -> Option<AccessibilityNodeId> {
        self.active_focus
    }

    pub fn active_modal(&self) -> Option<AccessibilityNodeId> {
        self.modal_stack.last().map(|entry| entry.0)
    }

    pub fn node(&self, id: AccessibilityNodeId) -> Option<&SemanticNode> {
        self.nodes.get(&id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn insert_node(
        &mut self,
        parent_id: AccessibilityNodeId,
        mut node: SemanticNode,
    ) -> Result<(), AccessibilityError> {
        if self.nodes.contains_key(&node.id) {
            return Err(AccessibilityError::DuplicateNodeId(node.id));
        }
        if !self.nodes.contains_key(&parent_id) {
            return Err(AccessibilityError::ParentNotFound(parent_id));
        }
        let child_id = node.id;
        node.parent = Some(parent_id);
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.push(child_id);
        }
        self.nodes.insert(child_id, node);
        self.mark_dirty(parent_id);
        self.mark_dirty(child_id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn update_node_state(
        &mut self,
        id: AccessibilityNodeId,
        state: NodeStateFlags,
        config: FocusTraversalConfig,
    ) -> Result<(), AccessibilityError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(AccessibilityError::NodeNotFound(id))?;
        node.state = state;
        self.mark_dirty(id);
        self.revision = self.revision.saturating_add(1);
        self.reconcile_focus_after_mutation(config);
        Ok(())
    }

    pub fn update_node_value(
        &mut self,
        id: AccessibilityNodeId,
        new_milli: i64,
        formatted_text: impl Into<String>,
    ) -> Result<(), AccessibilityError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(AccessibilityError::NodeNotFound(id))?;
        let spec = node
            .value
            .as_mut()
            .ok_or(AccessibilityError::NodeHasNoValueSpec(id))?;
        if new_milli < spec.min_milli || new_milli > spec.max_milli {
            return Err(AccessibilityError::ValueOutOfRange {
                current_milli: new_milli,
                min_milli: spec.min_milli,
                max_milli: spec.max_milli,
            });
        }
        spec.current_milli = new_milli;
        spec.formatted_text = formatted_text.into();
        self.mark_dirty(id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn step_node_value(
        &mut self,
        id: AccessibilityNodeId,
        delta_steps: i64,
    ) -> Result<String, AccessibilityError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(AccessibilityError::NodeNotFound(id))?;
        let spec = node
            .value
            .as_mut()
            .ok_or(AccessibilityError::NodeHasNoValueSpec(id))?;
        spec.step_clamped(delta_steps);
        let formatted = spec.formatted_text.clone();
        self.mark_dirty(id);
        self.revision = self.revision.saturating_add(1);
        Ok(formatted)
    }

    pub fn remove_subtree(
        &mut self,
        id: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> Result<usize, AccessibilityError> {
        if id == self.root_id {
            return Err(AccessibilityError::CannotRemoveRoot(id));
        }
        if !self.nodes.contains_key(&id) {
            return Err(AccessibilityError::NodeNotFound(id));
        }
        let parent_id = self.nodes.get(&id).and_then(|n| n.parent);
        let mut to_remove = Vec::new();
        self.collect_preorder(id, &mut to_remove);
        let remove_set: BTreeSet<AccessibilityNodeId> = to_remove.iter().copied().collect();

        if let Some(pid) = parent_id
            && let Some(parent) = self.nodes.get_mut(&pid)
        {
            parent.children.retain(|child| *child != id);
            self.mark_dirty(pid);
        }

        for removed_id in &to_remove {
            self.nodes.remove(removed_id);
            self.roving_active_descendants.remove(removed_id);
            self.dirty_nodes.remove(removed_id);
        }
        self.roving_active_descendants
            .retain(|_, active| !remove_set.contains(active));
        self.modal_stack
            .retain(|(modal_id, _)| !remove_set.contains(modal_id));

        if let Some(focus) = self.active_focus
            && remove_set.contains(&focus)
        {
            self.active_focus = None;
        }

        self.revision = self.revision.saturating_add(1);
        self.reconcile_focus_after_mutation(config);
        Ok(to_remove.len())
    }

    pub fn push_modal_scope(
        &mut self,
        modal_id: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        let node = self
            .nodes
            .get(&modal_id)
            .ok_or(AccessibilityError::NodeNotFound(modal_id))?;
        if node.role != SemanticRole::DialogModal && !node.state.modal {
            return Err(AccessibilityError::NodeNotModal(modal_id));
        }
        let previous = self.active_focus;
        self.modal_stack.push((modal_id, previous));
        self.mark_dirty(modal_id);
        self.revision = self.revision.saturating_add(1);

        let ring = self.compute_tab_ring(config);
        let next_focus = if let Some(first) = ring.first().copied() {
            first
        } else if self.is_eligible_for_focus(modal_id, config, true) {
            modal_id
        } else {
            self.modal_stack.pop();
            return Err(AccessibilityError::NoFocusableNodeInScope(modal_id));
        };

        self.active_focus = Some(next_focus);
        self.remember_roving_for(next_focus);
        Ok(FocusMoveOutcome {
            previous,
            current: next_focus,
            wrapped: false,
            crossed_landmark: self.enclosing_landmark(next_focus),
            scope_root: modal_id,
        })
    }

    pub fn pop_modal_scope(
        &mut self,
        config: FocusTraversalConfig,
    ) -> Result<Option<AccessibilityNodeId>, AccessibilityError> {
        let (modal_id, saved_focus) = self
            .modal_stack
            .pop()
            .ok_or(AccessibilityError::ModalStackEmpty)?;
        self.mark_dirty(modal_id);
        self.revision = self.revision.saturating_add(1);

        if let Some(prev) = saved_focus
            && self.is_eligible_for_focus(prev, config, true)
            && self.is_within_active_scope(prev, config)
        {
            self.active_focus = Some(prev);
            return Ok(Some(prev));
        }

        let ring = self.compute_tab_ring(config);
        self.active_focus = ring.first().copied();
        Ok(self.active_focus)
    }

    pub fn set_focus(
        &mut self,
        target: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        if !self.nodes.contains_key(&target) {
            return Err(AccessibilityError::NodeNotFound(target));
        }
        let scope_root = self.active_scope_root(config);
        if !self.is_descendant_or_self(target, scope_root) {
            return Err(AccessibilityError::NodeOutsideActiveModalScope {
                target,
                modal_root: scope_root,
            });
        }
        if !self.is_eligible_for_focus(target, config, true) {
            return Err(AccessibilityError::NodeNotFocusable(target));
        }
        let previous = self.active_focus;
        let prev_landmark = previous.and_then(|id| self.enclosing_landmark(id));
        let next_landmark = self.enclosing_landmark(target);
        self.active_focus = Some(target);
        self.remember_roving_for(target);
        self.mark_dirty(target);
        self.revision = self.revision.saturating_add(1);

        Ok(FocusMoveOutcome {
            previous,
            current: target,
            wrapped: false,
            crossed_landmark: if prev_landmark != next_landmark {
                next_landmark
            } else {
                None
            },
            scope_root,
        })
    }

    pub fn compute_tab_ring(&self, config: FocusTraversalConfig) -> Vec<AccessibilityNodeId> {
        let scope_root = self.active_scope_root(config);
        let mut preorder = Vec::new();
        self.collect_visible_preorder(scope_root, config, &mut preorder);

        let mut indexed: Vec<(u8, i32, usize, AccessibilityNodeId)> = Vec::new();
        let mut handled_roving_containers = BTreeSet::new();

        for (order_idx, node_id) in preorder.iter().copied().enumerate() {
            let Some(node) = self.nodes.get(&node_id) else {
                continue;
            };
            if node.focusability == FocusabilityPolicy::RovingTabIndex {
                if handled_roving_containers.insert(node_id)
                    && let Some(rep) = self.resolve_roving_representative(node_id, config)
                    && let Some(rep_node) = self.nodes.get(&rep)
                {
                    let bucket = if rep_node.tab_order > 0 { 0 } else { 1 };
                    indexed.push((bucket, rep_node.tab_order, order_idx, rep));
                }
                continue;
            }
            if self.enclosing_roving_container(node_id).is_some() {
                continue;
            }
            if node.focusability == FocusabilityPolicy::TabRing
                && self.is_eligible_for_focus(node_id, config, false)
            {
                let bucket = if node.tab_order > 0 { 0 } else { 1 };
                indexed.push((bucket, node.tab_order, order_idx, node_id));
            }
        }

        indexed.sort_by_key(|item| (item.0, item.1, item.2));
        indexed.into_iter().map(|item| item.3).collect()
    }

    pub fn move_focus(
        &mut self,
        direction: FocusDirection,
        config: FocusTraversalConfig,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        let scope_root = self.active_scope_root(config);
        match direction {
            FocusDirection::Forward | FocusDirection::Backward => {
                self.move_focus_tab_ring(direction, config, scope_root)
            }
            FocusDirection::Home | FocusDirection::End => {
                self.move_focus_edge(direction, config, scope_root)
            }
            FocusDirection::SpatialUp
            | FocusDirection::SpatialDown
            | FocusDirection::SpatialLeft
            | FocusDirection::SpatialRight => {
                self.move_focus_spatial(direction, config, scope_root)
            }
            FocusDirection::NextLandmark | FocusDirection::PrevLandmark => {
                self.move_focus_landmark(direction, config, scope_root)
            }
        }
    }

    pub fn audit_tree_integrity(&self) -> TreeAuditReport {
        let mut issues = Vec::new();
        let mut focusable_count = 0usize;
        let mut landmark_count = 0usize;

        for (id, node) in &self.nodes {
            if node.role.is_landmark() {
                landmark_count = landmark_count.saturating_add(1);
            }
            if matches!(
                node.focusability,
                FocusabilityPolicy::TabRing | FocusabilityPolicy::ProgrammaticOnly
            ) && !node.state.disabled
                && !node.state.hidden
            {
                focusable_count = focusable_count.saturating_add(1);
            }
            if node.role.requires_accessible_name()
                && node.name.trim().is_empty()
                && node.labelled_by.is_empty()
            {
                issues.push(TreeAuditIssue::MissingAccessibleName(*id));
            }
            for target in &node.labelled_by {
                if !self.nodes.contains_key(target) {
                    issues.push(TreeAuditIssue::DanglingRelationTarget {
                        source: *id,
                        relation: "labelled_by",
                        target: *target,
                    });
                }
            }
            for target in &node.described_by {
                if !self.nodes.contains_key(target) {
                    issues.push(TreeAuditIssue::DanglingRelationTarget {
                        source: *id,
                        relation: "described_by",
                        target: *target,
                    });
                }
            }
            for target in &node.controls {
                if !self.nodes.contains_key(target) {
                    issues.push(TreeAuditIssue::DanglingRelationTarget {
                        source: *id,
                        relation: "controls",
                        target: *target,
                    });
                }
            }
            if let Some(val) = &node.value
                && (val.min_milli > val.max_milli
                    || val.step_milli <= 0
                    || val.current_milli < val.min_milli
                    || val.current_milli > val.max_milli)
            {
                issues.push(TreeAuditIssue::InvalidValueRange(*id));
            }
            for child_id in &node.children {
                match self.nodes.get(child_id) {
                    Some(child) if child.parent == Some(*id) => {}
                    _ => issues.push(TreeAuditIssue::ParentChildMismatch {
                        parent: *id,
                        child: *child_id,
                    }),
                }
            }
        }

        TreeAuditReport {
            node_count: self.nodes.len(),
            focusable_count,
            landmark_count,
            issues,
        }
    }

    pub fn project_node_for_platform(
        &self,
        id: AccessibilityNodeId,
        backend: PlatformBackend,
    ) -> Result<PlatformNodeProjection, AccessibilityError> {
        let node = self
            .nodes
            .get(&id)
            .ok_or(AccessibilityError::NodeNotFound(id))?;
        let mapping = node.role.platform_mapping();
        let (platform_role, platform_subrole) = match backend {
            PlatformBackend::AriaWeb => (mapping.aria_role, None),
            PlatformBackend::WindowsUia => (mapping.uia_control_type, None),
            PlatformBackend::MacOsAx => (mapping.ax_role, mapping.ax_subrole),
        };

        let resolved_name = self.resolve_accessible_name(node);
        let resolved_description = self.resolve_accessible_description(node);
        let value_text = node.value.as_ref().map(|v| v.formatted_text.clone());
        let live_attribute = match (backend, node.live_politeness) {
            (_, LiveRegionPoliteness::Off) => "off",
            (PlatformBackend::AriaWeb, LiveRegionPoliteness::Polite) => "polite",
            (PlatformBackend::AriaWeb, LiveRegionPoliteness::Assertive) => "assertive",
            (PlatformBackend::WindowsUia, LiveRegionPoliteness::Polite) => "LiveSetting::Polite",
            (PlatformBackend::WindowsUia, LiveRegionPoliteness::Assertive) => {
                "LiveSetting::Assertive"
            }
            (PlatformBackend::MacOsAx, LiveRegionPoliteness::Polite) => "AXAnnouncementLow",
            (PlatformBackend::MacOsAx, LiveRegionPoliteness::Assertive) => "AXAnnouncementHigh",
        };

        let mut state_tokens = Vec::new();
        if node.state.disabled {
            state_tokens.push("disabled");
        }
        if node.state.hidden {
            state_tokens.push("hidden");
        }
        if let Some(exp) = node.state.expanded {
            state_tokens.push(if exp { "expanded" } else { "collapsed" });
        }
        if let Some(chk) = node.state.checked {
            state_tokens.push(if chk { "checked" } else { "unchecked" });
        }
        if node.state.selected {
            state_tokens.push("selected");
        }
        if let Some(prs) = node.state.pressed {
            state_tokens.push(if prs { "pressed" } else { "not_pressed" });
        }
        if node.state.busy {
            state_tokens.push("busy");
        }
        if node.state.read_only {
            state_tokens.push("read_only");
        }
        if node.state.modal {
            state_tokens.push("modal");
        }
        if node.state.invalid {
            state_tokens.push("invalid");
        }
        if self.active_focus == Some(id) {
            state_tokens.push("focused");
        }

        Ok(PlatformNodeProjection {
            id,
            backend,
            platform_role,
            platform_subrole,
            resolved_name,
            resolved_description,
            value_text,
            live_attribute,
            state_tokens,
        })
    }

    pub fn take_dirty_patch(&mut self) -> SemanticTreePatch {
        let dirty_nodes: Vec<AccessibilityNodeId> = self.dirty_nodes.iter().copied().collect();
        self.dirty_nodes.clear();
        SemanticTreePatch {
            revision: self.revision,
            dirty_nodes,
            active_focus: self.active_focus,
            active_modal: self.active_modal(),
        }
    }

    pub fn format_focus_announcement_zh(
        &self,
        id: AccessibilityNodeId,
    ) -> Result<String, AccessibilityError> {
        let node = self
            .nodes
            .get(&id)
            .ok_or(AccessibilityError::NodeNotFound(id))?;
        let name = self.resolve_accessible_name(node);
        let role_label = node.role.localized_label_zh();
        let mut parts = Vec::new();
        if !name.is_empty() {
            parts.push(name);
        }
        parts.push(role_label.to_string());
        if let Some(val) = &node.value {
            parts.push(val.formatted_text.clone());
        }
        if let Some(pressed) = node.state.pressed {
            parts.push(if pressed { "已开启" } else { "已关闭" }.to_string());
        }
        if let Some(checked) = node.state.checked {
            parts.push(if checked { "已勾选" } else { "未勾选" }.to_string());
        }
        if let Some(expanded) = node.state.expanded {
            parts.push(if expanded { "已展开" } else { "已折叠" }.to_string());
        }
        if node.state.selected {
            parts.push("已选中".to_string());
        }
        if node.state.disabled {
            parts.push("不可用".to_string());
        }
        if let Some(shortcut) = &node.shortcut_hint
            && !shortcut.trim().is_empty()
        {
            parts.push(format!("快捷键 {}", shortcut));
        }
        Ok(parts.join("，"))
    }

    fn active_scope_root(&self, config: FocusTraversalConfig) -> AccessibilityNodeId {
        if config.respect_modal_trap
            && let Some((modal_id, _)) = self.modal_stack.last()
        {
            return *modal_id;
        }
        self.root_id
    }

    fn is_within_active_scope(
        &self,
        id: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> bool {
        let scope_root = self.active_scope_root(config);
        self.is_descendant_or_self(id, scope_root)
    }

    fn is_descendant_or_self(
        &self,
        mut cursor: AccessibilityNodeId,
        ancestor: AccessibilityNodeId,
    ) -> bool {
        let mut guard = 0usize;
        while guard <= self.nodes.len() {
            if cursor == ancestor {
                return true;
            }
            match self.nodes.get(&cursor).and_then(|n| n.parent) {
                Some(parent) => cursor = parent,
                None => return false,
            }
            guard = guard.saturating_add(1);
        }
        false
    }

    fn is_effectively_hidden(&self, mut cursor: AccessibilityNodeId) -> bool {
        let mut guard = 0usize;
        while guard <= self.nodes.len() {
            let Some(node) = self.nodes.get(&cursor) else {
                return true;
            };
            if node.state.hidden {
                return true;
            }
            match node.parent {
                Some(parent) => cursor = parent,
                None => return false,
            }
            guard = guard.saturating_add(1);
        }
        false
    }

    fn is_eligible_for_focus(
        &self,
        id: AccessibilityNodeId,
        config: FocusTraversalConfig,
        allow_programmatic: bool,
    ) -> bool {
        let Some(node) = self.nodes.get(&id) else {
            return false;
        };
        if config.skip_hidden && self.is_effectively_hidden(id) {
            return false;
        }
        if config.skip_disabled && node.state.disabled {
            return false;
        }
        match node.focusability {
            FocusabilityPolicy::TabRing => true,
            FocusabilityPolicy::ProgrammaticOnly => allow_programmatic,
            FocusabilityPolicy::NonFocusable | FocusabilityPolicy::RovingTabIndex => false,
        }
    }

    fn enclosing_roving_container(&self, id: AccessibilityNodeId) -> Option<AccessibilityNodeId> {
        let mut cursor = self.nodes.get(&id).and_then(|n| n.parent);
        let mut guard = 0usize;
        while let Some(curr) = cursor {
            if guard > self.nodes.len() {
                break;
            }
            if let Some(node) = self.nodes.get(&curr) {
                if node.focusability == FocusabilityPolicy::RovingTabIndex {
                    return Some(curr);
                }
                cursor = node.parent;
            } else {
                break;
            }
            guard = guard.saturating_add(1);
        }
        None
    }

    fn enclosing_landmark(&self, id: AccessibilityNodeId) -> Option<AccessibilityNodeId> {
        let mut cursor = Some(id);
        let mut guard = 0usize;
        while let Some(curr) = cursor {
            if guard > self.nodes.len() {
                break;
            }
            if let Some(node) = self.nodes.get(&curr) {
                if node.role.is_landmark() {
                    return Some(curr);
                }
                cursor = node.parent;
            } else {
                break;
            }
            guard = guard.saturating_add(1);
        }
        None
    }

    fn roving_candidates(
        &self,
        container_id: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> Vec<AccessibilityNodeId> {
        let mut preorder = Vec::new();
        self.collect_visible_preorder(container_id, config, &mut preorder);
        preorder
            .into_iter()
            .filter(|id| {
                *id != container_id
                    && self.enclosing_roving_container(*id) == Some(container_id)
                    && self.is_eligible_for_focus(*id, config, false)
            })
            .collect()
    }

    fn resolve_roving_representative(
        &self,
        container_id: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> Option<AccessibilityNodeId> {
        let candidates = self.roving_candidates(container_id, config);
        if config.roving_group_entry_restores_last
            && let Some(saved) = self.roving_active_descendants.get(&container_id).copied()
            && candidates.contains(&saved)
        {
            return Some(saved);
        }
        candidates.first().copied()
    }

    fn remember_roving_for(&mut self, id: AccessibilityNodeId) {
        if let Some(container_id) = self.enclosing_roving_container(id) {
            self.roving_active_descendants.insert(container_id, id);
        }
    }

    fn move_focus_tab_ring(
        &mut self,
        direction: FocusDirection,
        config: FocusTraversalConfig,
        scope_root: AccessibilityNodeId,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        let ring = self.compute_tab_ring(config);
        if ring.is_empty() {
            return Err(AccessibilityError::NoFocusableNodeInScope(scope_root));
        }

        let previous = self.active_focus;
        let current_idx = previous.and_then(|prev| ring.iter().position(|id| *id == prev));

        let (next_idx, wrapped) = match (direction, current_idx) {
            (FocusDirection::Forward, None) => (0, false),
            (FocusDirection::Backward, None) => (ring.len() - 1, false),
            (FocusDirection::Forward, Some(idx)) => {
                if idx + 1 < ring.len() {
                    (idx + 1, false)
                } else if config.wrap_around {
                    (0, true)
                } else {
                    (idx, false)
                }
            }
            (FocusDirection::Backward, Some(idx)) => {
                if idx > 0 {
                    (idx - 1, false)
                } else if config.wrap_around {
                    (ring.len() - 1, true)
                } else {
                    (idx, false)
                }
            }
            _ => (0, false),
        };

        let next = ring[next_idx];
        let prev_landmark = previous.and_then(|id| self.enclosing_landmark(id));
        let next_landmark = self.enclosing_landmark(next);
        self.active_focus = Some(next);
        self.remember_roving_for(next);
        self.mark_dirty(next);
        self.revision = self.revision.saturating_add(1);

        Ok(FocusMoveOutcome {
            previous,
            current: next,
            wrapped,
            crossed_landmark: if prev_landmark != next_landmark {
                next_landmark
            } else {
                None
            },
            scope_root,
        })
    }

    fn move_focus_edge(
        &mut self,
        direction: FocusDirection,
        config: FocusTraversalConfig,
        scope_root: AccessibilityNodeId,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        let candidates = if let Some(curr) = self.active_focus
            && let Some(container) = self.enclosing_roving_container(curr)
        {
            self.roving_candidates(container, config)
        } else {
            self.compute_tab_ring(config)
        };
        if candidates.is_empty() {
            return Err(AccessibilityError::NoFocusableNodeInScope(scope_root));
        }
        let next = match direction {
            FocusDirection::Home => candidates[0],
            _ => candidates[candidates.len() - 1],
        };
        let previous = self.active_focus;
        let prev_landmark = previous.and_then(|id| self.enclosing_landmark(id));
        let next_landmark = self.enclosing_landmark(next);
        self.active_focus = Some(next);
        self.remember_roving_for(next);
        self.mark_dirty(next);
        self.revision = self.revision.saturating_add(1);
        Ok(FocusMoveOutcome {
            previous,
            current: next,
            wrapped: false,
            crossed_landmark: if prev_landmark != next_landmark {
                next_landmark
            } else {
                None
            },
            scope_root,
        })
    }

    fn move_focus_spatial(
        &mut self,
        direction: FocusDirection,
        config: FocusTraversalConfig,
        scope_root: AccessibilityNodeId,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        let previous = self.active_focus;
        let candidates = if let Some(curr) = previous
            && let Some(container) = self.enclosing_roving_container(curr)
        {
            self.roving_candidates(container, config)
        } else {
            let mut preorder = Vec::new();
            self.collect_visible_preorder(scope_root, config, &mut preorder);
            preorder
                .into_iter()
                .filter(|id| self.is_eligible_for_focus(*id, config, false))
                .collect()
        };

        if candidates.is_empty() {
            return Err(AccessibilityError::NoFocusableNodeInScope(scope_root));
        }

        let Some(curr_id) = previous else {
            return self.set_focus(candidates[0], config);
        };
        let Some(curr_node) = self.nodes.get(&curr_id) else {
            return self.set_focus(candidates[0], config);
        };
        let (cx, cy) = curr_node.bounds.center();

        let mut best: Option<(i64, AccessibilityNodeId)> = None;
        for cand_id in &candidates {
            if *cand_id == curr_id {
                continue;
            }
            let Some(cand_node) = self.nodes.get(cand_id) else {
                continue;
            };
            let (tx, ty) = cand_node.bounds.center();
            let dx = tx - cx;
            let dy = ty - cy;
            let (primary, secondary) = match direction {
                FocusDirection::SpatialRight => (dx, dy.abs()),
                FocusDirection::SpatialLeft => (-dx, dy.abs()),
                FocusDirection::SpatialDown => (dy, dx.abs()),
                FocusDirection::SpatialUp => (-dy, dx.abs()),
                _ => (0, 0),
            };
            if primary <= 0 {
                continue;
            }
            let score = primary.saturating_add(secondary.saturating_mul(3));
            match best {
                Some((best_score, best_id))
                    if score > best_score || (score == best_score && *cand_id > best_id) => {}
                _ => best = Some((score, *cand_id)),
            }
        }

        let (next, wrapped) = match best {
            Some((_, id)) => (id, false),
            None => {
                if config.wrap_around {
                    let fallback = match direction {
                        FocusDirection::SpatialRight | FocusDirection::SpatialDown => candidates[0],
                        _ => candidates[candidates.len() - 1],
                    };
                    (fallback, fallback != curr_id)
                } else {
                    (curr_id, false)
                }
            }
        };

        let prev_landmark = self.enclosing_landmark(curr_id);
        let next_landmark = self.enclosing_landmark(next);
        self.active_focus = Some(next);
        self.remember_roving_for(next);
        self.mark_dirty(next);
        self.revision = self.revision.saturating_add(1);

        Ok(FocusMoveOutcome {
            previous,
            current: next,
            wrapped,
            crossed_landmark: if prev_landmark != next_landmark {
                next_landmark
            } else {
                None
            },
            scope_root,
        })
    }

    fn move_focus_landmark(
        &mut self,
        direction: FocusDirection,
        config: FocusTraversalConfig,
        scope_root: AccessibilityNodeId,
    ) -> Result<FocusMoveOutcome, AccessibilityError> {
        let mut preorder = Vec::new();
        self.collect_visible_preorder(scope_root, config, &mut preorder);
        let landmarks: Vec<AccessibilityNodeId> = preorder
            .into_iter()
            .filter(|id| matches!(self.nodes.get(id), Some(n) if n.role.is_landmark()))
            .collect();

        if landmarks.is_empty() {
            return Err(AccessibilityError::NoLandmarkInScope(scope_root));
        }

        let previous = self.active_focus;
        let current_landmark = previous.and_then(|id| self.enclosing_landmark(id));
        let curr_idx = current_landmark.and_then(|lm| landmarks.iter().position(|id| *id == lm));

        let step_count = landmarks.len();
        let start_offset = match (direction, curr_idx) {
            (FocusDirection::NextLandmark, None) => 0,
            (FocusDirection::PrevLandmark, None) => step_count - 1,
            (FocusDirection::NextLandmark, Some(i)) => (i + 1) % step_count,
            (FocusDirection::PrevLandmark, Some(i)) => (i + step_count - 1) % step_count,
            _ => 0,
        };

        for offset in 0..step_count {
            let idx = match direction {
                FocusDirection::NextLandmark => (start_offset + offset) % step_count,
                _ => (start_offset + step_count - offset) % step_count,
            };
            let lm_id = landmarks[idx];
            if let Some(target) = self.first_focusable_in_subtree(lm_id, config) {
                let wrapped = match (direction, curr_idx) {
                    (FocusDirection::NextLandmark, Some(ci)) => idx <= ci,
                    (FocusDirection::PrevLandmark, Some(ci)) => idx >= ci,
                    _ => false,
                };
                self.active_focus = Some(target);
                self.remember_roving_for(target);
                self.mark_dirty(target);
                self.revision = self.revision.saturating_add(1);
                return Ok(FocusMoveOutcome {
                    previous,
                    current: target,
                    wrapped,
                    crossed_landmark: Some(lm_id),
                    scope_root,
                });
            }
        }

        Err(AccessibilityError::NoFocusableNodeInScope(scope_root))
    }

    fn first_focusable_in_subtree(
        &self,
        subtree_root: AccessibilityNodeId,
        config: FocusTraversalConfig,
    ) -> Option<AccessibilityNodeId> {
        let mut preorder = Vec::new();
        self.collect_visible_preorder(subtree_root, config, &mut preorder);
        for id in preorder {
            if let Some(node) = self.nodes.get(&id)
                && node.focusability == FocusabilityPolicy::RovingTabIndex
                && let Some(rep) = self.resolve_roving_representative(id, config)
            {
                return Some(rep);
            }
            if self.is_eligible_for_focus(id, config, false) {
                return Some(id);
            }
        }
        if self.is_eligible_for_focus(subtree_root, config, true) {
            Some(subtree_root)
        } else {
            None
        }
    }

    fn reconcile_focus_after_mutation(&mut self, config: FocusTraversalConfig) {
        if let Some(curr) = self.active_focus
            && self.is_eligible_for_focus(curr, config, true)
            && self.is_within_active_scope(curr, config)
        {
            return;
        }
        let ring = self.compute_tab_ring(config);
        self.active_focus = ring.first().copied();
    }

    fn resolve_accessible_name(&self, node: &SemanticNode) -> String {
        if !node.labelled_by.is_empty() {
            let mut labels = Vec::new();
            for target_id in &node.labelled_by {
                if let Some(target) = self.nodes.get(target_id)
                    && !target.name.trim().is_empty()
                {
                    labels.push(target.name.trim().to_string());
                }
            }
            if !labels.is_empty() {
                return labels.join(" ");
            }
        }
        node.name.trim().to_string()
    }

    fn resolve_accessible_description(&self, node: &SemanticNode) -> String {
        let mut segments = Vec::new();
        if !node.description.trim().is_empty() {
            segments.push(node.description.trim().to_string());
        }
        for target_id in &node.described_by {
            if let Some(target) = self.nodes.get(target_id) {
                if !target.description.trim().is_empty() {
                    segments.push(target.description.trim().to_string());
                } else if !target.name.trim().is_empty() {
                    segments.push(target.name.trim().to_string());
                }
            }
        }
        segments.join("；")
    }

    fn collect_preorder(&self, id: AccessibilityNodeId, out: &mut Vec<AccessibilityNodeId>) {
        out.push(id);
        if let Some(node) = self.nodes.get(&id) {
            for child in &node.children {
                self.collect_preorder(*child, out);
            }
        }
    }

    fn collect_visible_preorder(
        &self,
        id: AccessibilityNodeId,
        config: FocusTraversalConfig,
        out: &mut Vec<AccessibilityNodeId>,
    ) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        if config.skip_hidden && node.state.hidden {
            return;
        }
        out.push(id);
        for child in &node.children {
            self.collect_visible_preorder(*child, config, out);
        }
    }

    fn mark_dirty(&mut self, id: AccessibilityNodeId) {
        self.dirty_nodes.insert(id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeechPriority {
    Background,
    Polite,
    High,
    AssertiveInterrupt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnnouncementCategory {
    FocusChange,
    ParameterValue,
    TransportState,
    MeterAlert,
    ValidationError,
    DialogPrompt,
    SystemStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeechQueueConfig {
    pub max_queue_depth: usize,
    pub coalesce_window_ms: u64,
    pub min_gap_between_polite_ms: u64,
    pub interrupt_clears_lower_priority: bool,
    pub suppress_duplicate_text_window_ms: u64,
}

impl Default for SpeechQueueConfig {
    fn default() -> Self {
        Self {
            max_queue_depth: 16,
            coalesce_window_ms: 180,
            min_gap_between_polite_ms: 80,
            interrupt_clears_lower_priority: true,
            suppress_duplicate_text_window_ms: 400,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechAnnouncement {
    pub seq: u64,
    pub source_node: Option<AccessibilityNodeId>,
    pub category: AnnouncementCategory,
    pub priority: SpeechPriority,
    pub text: String,
    pub enqueued_at_ms: u64,
    pub coalesce_key: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechDispatchDecision {
    Enqueued { seq: u64, preempted_count: usize },
    Coalesced { replaced_seq: u64, new_seq: u64 },
    SuppressedDuplicate,
    DroppedOverflow,
}

#[derive(Debug, Clone)]
pub struct SpeechAnnouncementQueue {
    config: SpeechQueueConfig,
    next_seq: u64,
    pending: Vec<SpeechAnnouncement>,
    active: Option<SpeechAnnouncement>,
    last_spoken_text: Option<(String, u64)>,
    last_finished_ms: Option<u64>,
    interrupted_count: u64,
}

impl SpeechAnnouncementQueue {
    pub fn new(config: SpeechQueueConfig) -> Result<Self, AccessibilityError> {
        if config.max_queue_depth == 0 {
            return Err(AccessibilityError::InvalidQueueCapacity);
        }
        Ok(Self {
            config,
            next_seq: 1,
            pending: Vec::new(),
            active: None,
            last_spoken_text: None,
            last_finished_ms: None,
            interrupted_count: 0,
        })
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn active_utterance(&self) -> Option<&SpeechAnnouncement> {
        self.active.as_ref()
    }

    pub fn interrupted_count(&self) -> u64 {
        self.interrupted_count
    }

    pub fn enqueue(
        &mut self,
        source_node: Option<AccessibilityNodeId>,
        category: AnnouncementCategory,
        priority: SpeechPriority,
        text: impl Into<String>,
        now_ms: u64,
        coalesce_key: Option<String>,
    ) -> Result<SpeechDispatchDecision, AccessibilityError> {
        let trimmed = text.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(AccessibilityError::EmptyAnnouncementText);
        }

        if priority != SpeechPriority::AssertiveInterrupt
            && let Some((last_text, last_ts)) = &self.last_spoken_text
            && *last_text == trimmed
            && now_ms.saturating_sub(*last_ts) <= self.config.suppress_duplicate_text_window_ms
        {
            return Ok(SpeechDispatchDecision::SuppressedDuplicate);
        }

        if let Some(key) = &coalesce_key
            && let Some(pos) = self.pending.iter().position(|item| {
                item.coalesce_key.as_deref() == Some(key.as_str())
                    && now_ms.saturating_sub(item.enqueued_at_ms) <= self.config.coalesce_window_ms
            })
        {
            let replaced_seq = self.pending[pos].seq;
            let new_seq = self.allocate_seq();
            self.pending[pos] = SpeechAnnouncement {
                seq: new_seq,
                source_node,
                category,
                priority,
                text: trimmed,
                enqueued_at_ms: now_ms,
                coalesce_key,
            };
            self.sort_pending();
            return Ok(SpeechDispatchDecision::Coalesced {
                replaced_seq,
                new_seq,
            });
        }

        let mut preempted_count = 0usize;
        if priority == SpeechPriority::AssertiveInterrupt {
            if let Some(curr) = &self.active
                && curr.priority < SpeechPriority::AssertiveInterrupt
            {
                self.active = None;
                self.interrupted_count = self.interrupted_count.saturating_add(1);
                preempted_count = preempted_count.saturating_add(1);
            }
            if self.config.interrupt_clears_lower_priority {
                let before = self.pending.len();
                self.pending
                    .retain(|item| item.priority == SpeechPriority::AssertiveInterrupt);
                preempted_count = preempted_count.saturating_add(before - self.pending.len());
            }
        }

        if self.pending.len() >= self.config.max_queue_depth {
            let lowest_idx = self.find_lowest_priority_oldest_index();
            if let Some(idx) = lowest_idx {
                if self.pending[idx].priority <= priority {
                    self.pending.remove(idx);
                } else {
                    return Ok(SpeechDispatchDecision::DroppedOverflow);
                }
            } else {
                return Ok(SpeechDispatchDecision::DroppedOverflow);
            }
        }

        let seq = self.allocate_seq();
        self.pending.push(SpeechAnnouncement {
            seq,
            source_node,
            category,
            priority,
            text: trimmed,
            enqueued_at_ms: now_ms,
            coalesce_key,
        });
        self.sort_pending();

        Ok(SpeechDispatchDecision::Enqueued {
            seq,
            preempted_count,
        })
    }

    pub fn poll_next_to_speak(&mut self, now_ms: u64) -> Option<SpeechAnnouncement> {
        if self.active.is_some() || self.pending.is_empty() {
            return None;
        }
        let next_priority = self.pending[0].priority;
        if next_priority <= SpeechPriority::Polite
            && let Some(finished_ms) = self.last_finished_ms
            && now_ms.saturating_sub(finished_ms) < self.config.min_gap_between_polite_ms
        {
            return None;
        }
        let next = self.pending.remove(0);
        self.last_spoken_text = Some((next.text.clone(), now_ms));
        self.active = Some(next.clone());
        Some(next)
    }

    pub fn mark_utterance_finished(&mut self, seq: u64, now_ms: u64) -> bool {
        match &self.active {
            Some(curr) if curr.seq == seq => {
                self.active = None;
                self.last_finished_ms = Some(now_ms);
                true
            }
            _ => false,
        }
    }

    pub fn cancel_all(&mut self) -> usize {
        let mut canceled = self.pending.len();
        self.pending.clear();
        if self.active.take().is_some() {
            canceled = canceled.saturating_add(1);
            self.interrupted_count = self.interrupted_count.saturating_add(1);
        }
        canceled
    }

    fn allocate_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn sort_pending(&mut self) {
        self.pending
            .sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.seq.cmp(&b.seq)));
    }

    fn find_lowest_priority_oldest_index(&self) -> Option<usize> {
        let mut chosen: Option<(usize, SpeechPriority, u64)> = None;
        for (idx, item) in self.pending.iter().enumerate() {
            match chosen {
                Some((_, min_prio, min_seq))
                    if item.priority > min_prio
                        || (item.priority == min_prio && item.seq >= min_seq) => {}
                _ => chosen = Some((idx, item.priority, item.seq)),
            }
        }
        chosen.map(|entry| entry.0)
    }
}

#[derive(Debug, Clone)]
pub struct AccessibilityCoordinator {
    pub tree: SemanticTreeEngine,
    pub focus_config: FocusTraversalConfig,
    pub speech_queue: SpeechAnnouncementQueue,
}

impl AccessibilityCoordinator {
    pub fn new(
        root: SemanticNode,
        focus_config: FocusTraversalConfig,
        speech_config: SpeechQueueConfig,
    ) -> Result<Self, AccessibilityError> {
        let speech_queue = SpeechAnnouncementQueue::new(speech_config)?;
        Ok(Self {
            tree: SemanticTreeEngine::new(root),
            focus_config,
            speech_queue,
        })
    }

    pub fn move_focus_and_announce(
        &mut self,
        direction: FocusDirection,
        now_ms: u64,
    ) -> Result<(FocusMoveOutcome, SpeechDispatchDecision), AccessibilityError> {
        let outcome = self.tree.move_focus(direction, self.focus_config)?;
        let mut text = self.tree.format_focus_announcement_zh(outcome.current)?;
        if let Some(lm_id) = outcome.crossed_landmark
            && let Some(lm_node) = self.tree.node(lm_id)
            && !lm_node.name.trim().is_empty()
        {
            text = format!("进入{}，{}", lm_node.name.trim(), text);
        }
        let decision = self.speech_queue.enqueue(
            Some(outcome.current),
            AnnouncementCategory::FocusChange,
            SpeechPriority::High,
            text,
            now_ms,
            Some("focus_change".to_string()),
        )?;
        Ok((outcome, decision))
    }

    pub fn adjust_focused_value_and_announce(
        &mut self,
        delta_steps: i64,
        now_ms: u64,
    ) -> Result<(String, SpeechDispatchDecision), AccessibilityError> {
        let focus_id =
            self.tree
                .active_focus()
                .ok_or(AccessibilityError::NoFocusableNodeInScope(
                    self.tree.root_id(),
                ))?;
        let formatted = self.tree.step_node_value(focus_id, delta_steps)?;
        let node_name = self
            .tree
            .node(focus_id)
            .map(|n| n.name.clone())
            .ok_or(AccessibilityError::NodeNotFound(focus_id))?;
        let utterance = format!("{} {}", node_name, formatted);
        let decision = self.speech_queue.enqueue(
            Some(focus_id),
            AnnouncementCategory::ParameterValue,
            SpeechPriority::Polite,
            utterance,
            now_ms,
            Some(format!("param_{}", focus_id.0)),
        )?;
        Ok((formatted, decision))
    }

    pub fn push_modal_and_announce(
        &mut self,
        modal_id: AccessibilityNodeId,
        now_ms: u64,
    ) -> Result<(FocusMoveOutcome, SpeechDispatchDecision), AccessibilityError> {
        let outcome = self.tree.push_modal_scope(modal_id, self.focus_config)?;
        let modal_name = self
            .tree
            .node(modal_id)
            .map(|n| n.name.clone())
            .ok_or(AccessibilityError::NodeNotFound(modal_id))?;
        let focus_text = self.tree.format_focus_announcement_zh(outcome.current)?;
        let text = format!("打开对话框 {}，{}", modal_name, focus_text);
        let decision = self.speech_queue.enqueue(
            Some(modal_id),
            AnnouncementCategory::DialogPrompt,
            SpeechPriority::AssertiveInterrupt,
            text,
            now_ms,
            None,
        )?;
        Ok((outcome, decision))
    }

    pub fn pop_modal_and_announce(
        &mut self,
        now_ms: u64,
    ) -> Result<(Option<AccessibilityNodeId>, SpeechDispatchDecision), AccessibilityError> {
        let restored = self.tree.pop_modal_scope(self.focus_config)?;
        let text = match restored {
            Some(id) => {
                let focus_text = self.tree.format_focus_announcement_zh(id)?;
                format!("关闭对话框，焦点返回 {}", focus_text)
            }
            None => "关闭对话框".to_string(),
        };
        let decision = self.speech_queue.enqueue(
            restored,
            AnnouncementCategory::DialogPrompt,
            SpeechPriority::High,
            text,
            now_ms,
            Some("modal_close".to_string()),
        )?;
        Ok((restored, decision))
    }

    pub fn emit_live_region_update(
        &mut self,
        node_id: AccessibilityNodeId,
        message: impl Into<String>,
        now_ms: u64,
    ) -> Result<Option<SpeechDispatchDecision>, AccessibilityError> {
        let politeness = self
            .tree
            .node(node_id)
            .map(|n| n.live_politeness)
            .ok_or(AccessibilityError::NodeNotFound(node_id))?;
        let priority = match politeness {
            LiveRegionPoliteness::Off => return Ok(None),
            LiveRegionPoliteness::Polite => SpeechPriority::Polite,
            LiveRegionPoliteness::Assertive => SpeechPriority::AssertiveInterrupt,
        };
        let category = match politeness {
            LiveRegionPoliteness::Assertive => AnnouncementCategory::MeterAlert,
            _ => AnnouncementCategory::SystemStatus,
        };
        let decision = self.speech_queue.enqueue(
            Some(node_id),
            category,
            priority,
            message,
            now_ms,
            Some(format!("live_{}", node_id.0)),
        )?;
        Ok(Some(decision))
    }
}

#[cfg(test)]
mod tests;
