use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Bus,
    Folder,
    Master,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeightPreset {
    Micro,
    Compact,
    Standard,
    Expanded,
    Large,
}

impl HeightPreset {
    pub fn ordered() -> Vec<Self> {
        vec![
            Self::Micro,
            Self::Compact,
            Self::Standard,
            Self::Expanded,
            Self::Large,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Micro => "极简",
            Self::Compact => "紧凑",
            Self::Standard => "标准",
            Self::Expanded => "展开",
            Self::Large => "大号",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeaderControl {
    Mute,
    Solo,
    RecordArm,
    Pan,
    AutomationExpand,
}

impl HeaderControl {
    pub fn ordered() -> Vec<Self> {
        vec![
            Self::Mute,
            Self::Solo,
            Self::RecordArm,
            Self::Pan,
            Self::AutomationExpand,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mute => "静音",
            Self::Solo => "独奏",
            Self::RecordArm => "录音准备",
            Self::Pan => "声像",
            Self::AutomationExpand => "自动化展开",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ControlVisibility {
    Hidden,
    IconOnly,
    Full,
}

impl ControlVisibility {
    pub fn is_visible(self) -> bool {
        !matches!(self, Self::Hidden)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlBreakpoint {
    pub min_height_px: u32,
    pub visibility: ControlVisibility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlSlotLayout {
    pub control: HeaderControl,
    pub visibility: ControlVisibility,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl ControlSlotLayout {
    pub fn contains_point(&self, px: u32, py: u32) -> bool {
        if !self.visibility.is_visible() {
            return false;
        }
        let right = self.x.saturating_add(self.width);
        let bottom = self.y.saturating_add(self.height);
        px >= self.x && px < right && py >= self.y && py < bottom
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderLayout {
    pub height_px: u32,
    pub preset: Option<HeightPreset>,
    pub indent_px: u32,
    pub content_left_px: u32,
    pub content_width_px: u32,
    pub controls: BTreeMap<HeaderControl, ControlSlotLayout>,
    pub collapsed_controls: BTreeSet<HeaderControl>,
}

impl HeaderLayout {
    pub fn hit_test_control(&self, x: u32, y: u32) -> Option<HeaderControl> {
        for control in HeaderControl::ordered() {
            if let Some(slot) = self.controls.get(&control)
                && slot.contains_point(x, y)
            {
                return Some(control);
            }
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeaderSpecError {
    InvalidHeightRange {
        min_px: u32,
        max_px: u32,
    },
    InvalidPresetTable,
    InvalidBreakpointOrder {
        control: HeaderControl,
    },
    InvalidHeaderWidth {
        width_px: u32,
    },
    InvalidIndentConfig {
        step_px: u32,
        max_depth: u32,
    },
    InvalidViewport {
        viewport_height_px: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    DuplicateTrack {
        track_id: u64,
    },
    InvalidParent {
        track_id: u64,
        parent_id: u64,
    },
    ParentMustBeFolder {
        track_id: u64,
        parent_id: u64,
    },
    CyclicHierarchy {
        track_id: u64,
    },
    DragAlreadyActive {
        track_id: u64,
    },
    DragNotActive,
    HeightOutOfBounds {
        height_px: u32,
        min_px: u32,
        max_px: u32,
    },
    PresetMissing {
        preset: HeightPreset,
    },
}

impl fmt::Display for HeaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHeightRange { min_px, max_px } => {
                write!(f, "轨道高度范围无效：最小 {}px，最大 {}px", min_px, max_px)
            }
            Self::InvalidPresetTable => {
                write!(f, "轨道高度预设表不完整或未严格递增")
            }
            Self::InvalidBreakpointOrder { control } => {
                write!(f, "控件断点配置未按高度升序排列：{}", control.label())
            }
            Self::InvalidHeaderWidth { width_px } => {
                write!(f, "轨道头宽度无效：{}px，至少需要 120px", width_px)
            }
            Self::InvalidIndentConfig { step_px, max_depth } => {
                write!(
                    f,
                    "文件夹缩进配置无效：步长 {}px，最大层级 {}",
                    step_px, max_depth
                )
            }
            Self::InvalidViewport { viewport_height_px } => {
                write!(f, "虚拟滚动视口高度无效：{}px", viewport_height_px)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到轨道：{}", track_id)
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "重复的轨道编号：{}", track_id)
            }
            Self::InvalidParent {
                track_id,
                parent_id,
            } => {
                write!(f, "轨道 {} 的父级轨道 {} 不存在", track_id, parent_id)
            }
            Self::ParentMustBeFolder {
                track_id,
                parent_id,
            } => {
                write!(
                    f,
                    "轨道 {} 的父级轨道 {} 必须是文件夹轨道",
                    track_id, parent_id
                )
            }
            Self::CyclicHierarchy { track_id } => {
                write!(f, "检测到循环的文件夹层级，涉及轨道：{}", track_id)
            }
            Self::DragAlreadyActive { track_id } => {
                write!(f, "当前已有正在拖拽缩放的轨道：{}", track_id)
            }
            Self::DragNotActive => {
                write!(f, "当前没有正在进行的轨道高度拖拽会话")
            }
            Self::HeightOutOfBounds {
                height_px,
                min_px,
                max_px,
            } => {
                write!(
                    f,
                    "轨道高度 {}px 超出允许范围 {}px..={}px",
                    height_px, min_px, max_px
                )
            }
            Self::PresetMissing { preset } => {
                write!(f, "缺少高度预设配置：{}", preset.label())
            }
        }
    }
}

impl std::error::Error for HeaderSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeightPolicy {
    pub min_px: u32,
    pub max_px: u32,
    pub header_width_px: u32,
    pub indent_step_px: u32,
    pub max_indent_depth: u32,
    pub snap_threshold_px: u32,
    pub preset_heights: BTreeMap<HeightPreset, u32>,
    pub control_breakpoints: BTreeMap<HeaderControl, Vec<ControlBreakpoint>>,
}

impl HeightPolicy {
    pub fn default_policy() -> Self {
        let mut preset_heights = BTreeMap::new();
        preset_heights.insert(HeightPreset::Micro, 24);
        preset_heights.insert(HeightPreset::Compact, 36);
        preset_heights.insert(HeightPreset::Standard, 56);
        preset_heights.insert(HeightPreset::Expanded, 84);
        preset_heights.insert(HeightPreset::Large, 128);

        let mut control_breakpoints = BTreeMap::new();
        control_breakpoints.insert(
            HeaderControl::Mute,
            vec![
                ControlBreakpoint {
                    min_height_px: 20,
                    visibility: ControlVisibility::IconOnly,
                },
                ControlBreakpoint {
                    min_height_px: 56,
                    visibility: ControlVisibility::Full,
                },
            ],
        );
        control_breakpoints.insert(
            HeaderControl::Solo,
            vec![
                ControlBreakpoint {
                    min_height_px: 24,
                    visibility: ControlVisibility::IconOnly,
                },
                ControlBreakpoint {
                    min_height_px: 56,
                    visibility: ControlVisibility::Full,
                },
            ],
        );
        control_breakpoints.insert(
            HeaderControl::RecordArm,
            vec![
                ControlBreakpoint {
                    min_height_px: 36,
                    visibility: ControlVisibility::IconOnly,
                },
                ControlBreakpoint {
                    min_height_px: 72,
                    visibility: ControlVisibility::Full,
                },
            ],
        );
        control_breakpoints.insert(
            HeaderControl::Pan,
            vec![
                ControlBreakpoint {
                    min_height_px: 56,
                    visibility: ControlVisibility::IconOnly,
                },
                ControlBreakpoint {
                    min_height_px: 84,
                    visibility: ControlVisibility::Full,
                },
            ],
        );
        control_breakpoints.insert(
            HeaderControl::AutomationExpand,
            vec![
                ControlBreakpoint {
                    min_height_px: 64,
                    visibility: ControlVisibility::IconOnly,
                },
                ControlBreakpoint {
                    min_height_px: 108,
                    visibility: ControlVisibility::Full,
                },
            ],
        );

        Self {
            min_px: 20,
            max_px: 240,
            header_width_px: 260,
            indent_step_px: 14,
            max_indent_depth: 6,
            snap_threshold_px: 4,
            preset_heights,
            control_breakpoints,
        }
    }

    pub fn validate(&self) -> Result<(), HeaderSpecError> {
        if self.min_px < 16 || self.max_px <= self.min_px {
            return Err(HeaderSpecError::InvalidHeightRange {
                min_px: self.min_px,
                max_px: self.max_px,
            });
        }
        if self.header_width_px < 120 {
            return Err(HeaderSpecError::InvalidHeaderWidth {
                width_px: self.header_width_px,
            });
        }
        if self.indent_step_px == 0 || self.max_indent_depth == 0 {
            return Err(HeaderSpecError::InvalidIndentConfig {
                step_px: self.indent_step_px,
                max_depth: self.max_indent_depth,
            });
        }

        let mut prev_preset_height = 0u32;
        for preset in HeightPreset::ordered() {
            let height = *self
                .preset_heights
                .get(&preset)
                .ok_or(HeaderSpecError::InvalidPresetTable)?;
            if height < self.min_px || height > self.max_px || height <= prev_preset_height {
                return Err(HeaderSpecError::InvalidPresetTable);
            }
            prev_preset_height = height;
        }

        for control in HeaderControl::ordered() {
            let Some(points) = self.control_breakpoints.get(&control) else {
                return Err(HeaderSpecError::InvalidBreakpointOrder { control });
            };
            let mut last = 0u32;
            for (idx, bp) in points.iter().enumerate() {
                if bp.min_height_px < self.min_px
                    || bp.min_height_px > self.max_px
                    || (idx > 0 && bp.min_height_px <= last)
                {
                    return Err(HeaderSpecError::InvalidBreakpointOrder { control });
                }
                last = bp.min_height_px;
            }
        }

        Ok(())
    }

    pub fn preset_height(&self, preset: HeightPreset) -> Result<u32, HeaderSpecError> {
        self.preset_heights
            .get(&preset)
            .copied()
            .ok_or(HeaderSpecError::PresetMissing { preset })
    }

    pub fn clamp_height(&self, candidate_px: i64) -> u32 {
        let low = i64::from(self.min_px);
        let high = i64::from(self.max_px);
        candidate_px.clamp(low, high) as u32
    }

    pub fn nearest_preset(&self, height_px: u32) -> Option<(HeightPreset, u32)> {
        let mut best: Option<(HeightPreset, u32, u32)> = None;
        for preset in HeightPreset::ordered() {
            if let Some(&target) = self.preset_heights.get(&preset) {
                let dist = height_px.abs_diff(target);
                match best {
                    None => best = Some((preset, target, dist)),
                    Some((_, _, best_dist)) if dist < best_dist => {
                        best = Some((preset, target, dist));
                    }
                    _ => {}
                }
            }
        }
        best.map(|(preset, target, _)| (preset, target))
    }

    pub fn snap_height(
        &self,
        candidate_px: i64,
        snap_enabled: bool,
    ) -> (u32, Option<HeightPreset>) {
        let clamped = self.clamp_height(candidate_px);
        if !snap_enabled {
            return (clamped, self.exact_preset(clamped));
        }
        if let Some((preset, target)) = self.nearest_preset(clamped)
            && clamped.abs_diff(target) <= self.snap_threshold_px
        {
            return (target, Some(preset));
        }
        (clamped, None)
    }

    pub fn exact_preset(&self, height_px: u32) -> Option<HeightPreset> {
        for preset in HeightPreset::ordered() {
            if self.preset_heights.get(&preset).copied() == Some(height_px) {
                return Some(preset);
            }
        }
        None
    }

    pub fn indent_px(&self, depth: u32) -> u32 {
        depth
            .min(self.max_indent_depth)
            .saturating_mul(self.indent_step_px)
    }

    pub fn control_visibility(
        &self,
        control: HeaderControl,
        height_px: u32,
        kind: TrackKind,
    ) -> ControlVisibility {
        if matches!(control, HeaderControl::RecordArm)
            && matches!(kind, TrackKind::Bus | TrackKind::Folder | TrackKind::Master)
        {
            return ControlVisibility::Hidden;
        }
        if matches!(control, HeaderControl::Solo) && matches!(kind, TrackKind::Master) {
            return ControlVisibility::Hidden;
        }
        let Some(points) = self.control_breakpoints.get(&control) else {
            return ControlVisibility::Hidden;
        };
        let mut active = ControlVisibility::Hidden;
        for bp in points {
            if height_px >= bp.min_height_px {
                active = bp.visibility;
            }
        }
        active
    }

    pub fn visible_controls(&self, height_px: u32, kind: TrackKind) -> BTreeSet<HeaderControl> {
        let mut set = BTreeSet::new();
        for control in HeaderControl::ordered() {
            if self
                .control_visibility(control, height_px, kind)
                .is_visible()
            {
                set.insert(control);
            }
        }
        set
    }

    pub fn compute_header_layout(
        &self,
        height_px: u32,
        depth: u32,
        kind: TrackKind,
    ) -> Result<HeaderLayout, HeaderSpecError> {
        if height_px < self.min_px || height_px > self.max_px {
            return Err(HeaderSpecError::HeightOutOfBounds {
                height_px,
                min_px: self.min_px,
                max_px: self.max_px,
            });
        }
        let indent = self.indent_px(depth);
        let base_pad = 6u32;
        let content_left_px = indent.saturating_add(base_pad);
        let content_width_px = self.header_width_px.saturating_sub(content_left_px);
        let mut controls = BTreeMap::new();
        let mut collapsed_controls = BTreeSet::new();

        let button_h = if height_px >= 56 { 20 } else { 16 };
        let row_gap = 4u32;
        let col_gap = 4u32;

        let mut cursor_x = content_left_px;
        let mut cursor_y = if height_px >= 56 { 28u32 } else { 4u32 };

        for control in HeaderControl::ordered() {
            let vis = self.control_visibility(control, height_px, kind);
            if !vis.is_visible() {
                let applicable = !matches!(
                    (control, kind),
                    (
                        HeaderControl::RecordArm,
                        TrackKind::Bus | TrackKind::Folder | TrackKind::Master
                    ) | (HeaderControl::Solo, TrackKind::Master)
                );
                if applicable {
                    collapsed_controls.insert(control);
                }
                continue;
            }
            let width = match (control, vis) {
                (HeaderControl::Pan, ControlVisibility::Full) => 64,
                (HeaderControl::Pan, ControlVisibility::IconOnly) => 36,
                (HeaderControl::AutomationExpand, ControlVisibility::Full) => 76,
                (_, ControlVisibility::Full) => 40,
                (_, ControlVisibility::IconOnly) => 20,
                (_, ControlVisibility::Hidden) => 0,
            };
            if cursor_x.saturating_add(width) > self.header_width_px.saturating_sub(base_pad) {
                cursor_x = content_left_px;
                cursor_y = cursor_y.saturating_add(button_h).saturating_add(row_gap);
            }
            if cursor_y.saturating_add(button_h) > height_px {
                collapsed_controls.insert(control);
                continue;
            }
            controls.insert(
                control,
                ControlSlotLayout {
                    control,
                    visibility: vis,
                    x: cursor_x,
                    y: cursor_y,
                    width,
                    height: button_h,
                },
            );
            cursor_x = cursor_x.saturating_add(width).saturating_add(col_gap);
        }

        Ok(HeaderLayout {
            height_px,
            preset: self.exact_preset(height_px),
            indent_px: indent,
            content_left_px,
            content_width_px,
            controls,
            collapsed_controls,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragResizeSession {
    pub track_id: u64,
    pub start_pointer_y: i32,
    pub start_height_px: u32,
    pub current_height_px: u32,
    pub snapped_preset: Option<HeightPreset>,
    pub snap_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackHeaderNode {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub kind: TrackKind,
    pub height_px: u32,
    pub folder_collapsed: bool,
    pub automation_lane_height_px: u32,
    pub automation_expanded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleTrackRow {
    pub track_id: u64,
    pub kind: TrackKind,
    pub depth: u32,
    pub indent_px: u32,
    pub y_start_px: u64,
    pub y_end_px: u64,
    pub header_height_px: u32,
    pub automation_height_px: u32,
    pub total_height_px: u32,
    pub preset: Option<HeightPreset>,
    pub visible_controls: BTreeSet<HeaderControl>,
    pub collapsed_controls: BTreeSet<HeaderControl>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualScrollWindow {
    pub viewport_y_px: u64,
    pub viewport_height_px: u64,
    pub overscan_px: u64,
    pub total_content_height_px: u64,
    pub first_row_index: usize,
    pub end_row_index: usize,
    pub rows: Vec<VisibleTrackRow>,
}

#[derive(Clone, Debug)]
pub struct TrackHeaderModel {
    policy: HeightPolicy,
    order: Vec<u64>,
    nodes: BTreeMap<u64, TrackHeaderNode>,
    active_drag: Option<DragResizeSession>,
}

impl TrackHeaderModel {
    pub fn new(policy: HeightPolicy) -> Result<Self, HeaderSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            order: Vec::new(),
            nodes: BTreeMap::new(),
            active_drag: None,
        })
    }

    pub fn policy(&self) -> &HeightPolicy {
        &self.policy
    }

    pub fn active_drag(&self) -> Option<&DragResizeSession> {
        self.active_drag.as_ref()
    }

    pub fn track_height(&self, track_id: u64) -> Result<u32, HeaderSpecError> {
        self.nodes
            .get(&track_id)
            .map(|n| n.height_px)
            .ok_or(HeaderSpecError::TrackNotFound { track_id })
    }

    pub fn insert_track(&mut self, node: TrackHeaderNode) -> Result<(), HeaderSpecError> {
        if self.nodes.contains_key(&node.id) {
            return Err(HeaderSpecError::DuplicateTrack { track_id: node.id });
        }
        if node.height_px < self.policy.min_px || node.height_px > self.policy.max_px {
            return Err(HeaderSpecError::HeightOutOfBounds {
                height_px: node.height_px,
                min_px: self.policy.min_px,
                max_px: self.policy.max_px,
            });
        }
        if let Some(parent_id) = node.parent_id {
            if parent_id == node.id {
                return Err(HeaderSpecError::CyclicHierarchy { track_id: node.id });
            }
            let parent = self
                .nodes
                .get(&parent_id)
                .ok_or(HeaderSpecError::InvalidParent {
                    track_id: node.id,
                    parent_id,
                })?;
            if !matches!(parent.kind, TrackKind::Folder) {
                return Err(HeaderSpecError::ParentMustBeFolder {
                    track_id: node.id,
                    parent_id,
                });
            }
        }
        let id = node.id;
        self.nodes.insert(id, node);
        self.order.push(id);
        Ok(())
    }

    pub fn set_track_height(
        &mut self,
        track_id: u64,
        height_px: u32,
    ) -> Result<u32, HeaderSpecError> {
        if height_px < self.policy.min_px || height_px > self.policy.max_px {
            return Err(HeaderSpecError::HeightOutOfBounds {
                height_px,
                min_px: self.policy.min_px,
                max_px: self.policy.max_px,
            });
        }
        let node = self
            .nodes
            .get_mut(&track_id)
            .ok_or(HeaderSpecError::TrackNotFound { track_id })?;
        node.height_px = height_px;
        Ok(height_px)
    }

    pub fn apply_preset(
        &mut self,
        track_id: u64,
        preset: HeightPreset,
    ) -> Result<u32, HeaderSpecError> {
        let height = self.policy.preset_height(preset)?;
        self.set_track_height(track_id, height)
    }

    pub fn apply_preset_all(&mut self, preset: HeightPreset) -> Result<u32, HeaderSpecError> {
        let height = self.policy.preset_height(preset)?;
        for node in self.nodes.values_mut() {
            node.height_px = height;
        }
        Ok(height)
    }

    pub fn step_preset(
        &mut self,
        track_id: u64,
        step_up: bool,
    ) -> Result<(HeightPreset, u32), HeaderSpecError> {
        let current = self.track_height(track_id)?;
        let ordered = HeightPreset::ordered();
        let target = if step_up {
            let mut chosen = ordered[ordered.len() - 1];
            for preset in &ordered {
                let h = self.policy.preset_height(*preset)?;
                if h > current {
                    chosen = *preset;
                    break;
                }
            }
            chosen
        } else {
            let mut chosen = ordered[0];
            for preset in ordered.iter().rev() {
                let h = self.policy.preset_height(*preset)?;
                if h < current {
                    chosen = *preset;
                    break;
                }
            }
            chosen
        };
        let height = self.apply_preset(track_id, target)?;
        Ok((target, height))
    }

    pub fn toggle_folder_collapsed(&mut self, track_id: u64) -> Result<bool, HeaderSpecError> {
        let node = self
            .nodes
            .get_mut(&track_id)
            .ok_or(HeaderSpecError::TrackNotFound { track_id })?;
        if !matches!(node.kind, TrackKind::Folder) {
            return Err(HeaderSpecError::ParentMustBeFolder {
                track_id,
                parent_id: track_id,
            });
        }
        node.folder_collapsed = !node.folder_collapsed;
        Ok(node.folder_collapsed)
    }

    pub fn toggle_automation_expanded(&mut self, track_id: u64) -> Result<bool, HeaderSpecError> {
        let node = self
            .nodes
            .get_mut(&track_id)
            .ok_or(HeaderSpecError::TrackNotFound { track_id })?;
        node.automation_expanded = !node.automation_expanded;
        Ok(node.automation_expanded)
    }

    pub fn begin_drag(
        &mut self,
        track_id: u64,
        start_pointer_y: i32,
        snap_enabled: bool,
    ) -> Result<(), HeaderSpecError> {
        if let Some(existing) = &self.active_drag {
            return Err(HeaderSpecError::DragAlreadyActive {
                track_id: existing.track_id,
            });
        }
        let start_height_px = self.track_height(track_id)?;
        let snapped_preset = self.policy.exact_preset(start_height_px);
        self.active_drag = Some(DragResizeSession {
            track_id,
            start_pointer_y,
            start_height_px,
            current_height_px: start_height_px,
            snapped_preset,
            snap_enabled,
        });
        Ok(())
    }

    pub fn update_drag(
        &mut self,
        pointer_y: i32,
    ) -> Result<(u32, Option<HeightPreset>), HeaderSpecError> {
        let session = self
            .active_drag
            .as_mut()
            .ok_or(HeaderSpecError::DragNotActive)?;
        let delta = i64::from(pointer_y) - i64::from(session.start_pointer_y);
        let candidate = i64::from(session.start_height_px) + delta;
        let (next_height, preset) = self.policy.snap_height(candidate, session.snap_enabled);
        session.current_height_px = next_height;
        session.snapped_preset = preset;
        let track_id = session.track_id;
        if let Some(node) = self.nodes.get_mut(&track_id) {
            node.height_px = next_height;
        }
        Ok((next_height, preset))
    }

    pub fn commit_drag(&mut self) -> Result<(u64, u32, Option<HeightPreset>), HeaderSpecError> {
        let session = self
            .active_drag
            .take()
            .ok_or(HeaderSpecError::DragNotActive)?;
        self.set_track_height(session.track_id, session.current_height_px)?;
        Ok((
            session.track_id,
            session.current_height_px,
            session.snapped_preset,
        ))
    }

    pub fn cancel_drag(&mut self) -> Result<u32, HeaderSpecError> {
        let session = self
            .active_drag
            .take()
            .ok_or(HeaderSpecError::DragNotActive)?;
        self.set_track_height(session.track_id, session.start_height_px)
    }

    pub fn header_layout_for(&self, track_id: u64) -> Result<HeaderLayout, HeaderSpecError> {
        let node = self
            .nodes
            .get(&track_id)
            .ok_or(HeaderSpecError::TrackNotFound { track_id })?;
        let (depth, _) = self.resolve_hierarchy(track_id)?;
        self.policy
            .compute_header_layout(node.height_px, depth, node.kind)
    }

    fn resolve_hierarchy(&self, track_id: u64) -> Result<(u32, bool), HeaderSpecError> {
        let mut depth = 0u32;
        let mut hidden_by_ancestor = false;
        let mut visited = BTreeSet::new();
        visited.insert(track_id);
        let mut cursor = self
            .nodes
            .get(&track_id)
            .ok_or(HeaderSpecError::TrackNotFound { track_id })?
            .parent_id;

        while let Some(parent_id) = cursor {
            if !visited.insert(parent_id) {
                return Err(HeaderSpecError::CyclicHierarchy { track_id });
            }
            let parent = self
                .nodes
                .get(&parent_id)
                .ok_or(HeaderSpecError::InvalidParent {
                    track_id,
                    parent_id,
                })?;
            depth = depth.saturating_add(1);
            if parent.folder_collapsed {
                hidden_by_ancestor = true;
            }
            cursor = parent.parent_id;
        }
        Ok((depth, hidden_by_ancestor))
    }

    pub fn effective_rows(&self) -> Result<Vec<VisibleTrackRow>, HeaderSpecError> {
        let mut rows = Vec::new();
        let mut y_cursor = 0u64;

        for &track_id in &self.order {
            let node = self
                .nodes
                .get(&track_id)
                .ok_or(HeaderSpecError::TrackNotFound { track_id })?;
            let (depth, hidden) = self.resolve_hierarchy(track_id)?;
            if hidden {
                continue;
            }
            let layout = self
                .policy
                .compute_header_layout(node.height_px, depth, node.kind)?;
            let automation_height_px = if node.automation_expanded {
                node.automation_lane_height_px
            } else {
                0
            };
            let total_height_px = node.height_px.saturating_add(automation_height_px);
            let y_end_px = y_cursor.saturating_add(u64::from(total_height_px));
            let visible_controls = layout.controls.keys().copied().collect();

            rows.push(VisibleTrackRow {
                track_id,
                kind: node.kind,
                depth,
                indent_px: layout.indent_px,
                y_start_px: y_cursor,
                y_end_px,
                header_height_px: node.height_px,
                automation_height_px,
                total_height_px,
                preset: layout.preset,
                visible_controls,
                collapsed_controls: layout.collapsed_controls,
            });
            y_cursor = y_end_px;
        }

        Ok(rows)
    }

    pub fn compute_virtual_window(
        &self,
        viewport_y_px: u64,
        viewport_height_px: u64,
        overscan_px: u64,
    ) -> Result<VirtualScrollWindow, HeaderSpecError> {
        if viewport_height_px == 0 {
            return Err(HeaderSpecError::InvalidViewport { viewport_height_px });
        }
        let all_rows = self.effective_rows()?;
        let total_content_height_px = all_rows.last().map(|r| r.y_end_px).unwrap_or(0);
        let window_start = viewport_y_px.saturating_sub(overscan_px);
        let window_end = viewport_y_px
            .saturating_add(viewport_height_px)
            .saturating_add(overscan_px);

        let first_row_index = all_rows.partition_point(|row| row.y_end_px <= window_start);
        let end_row_index = all_rows.partition_point(|row| row.y_start_px < window_end);
        let sliced = if first_row_index < end_row_index {
            all_rows[first_row_index..end_row_index].to_vec()
        } else {
            Vec::new()
        };

        Ok(VirtualScrollWindow {
            viewport_y_px,
            viewport_height_px,
            overscan_px,
            total_content_height_px,
            first_row_index,
            end_row_index,
            rows: sliced,
        })
    }

    pub fn hit_test_track(
        &self,
        content_y_px: u64,
    ) -> Result<Option<VisibleTrackRow>, HeaderSpecError> {
        let all_rows = self.effective_rows()?;
        let idx = all_rows.partition_point(|row| row.y_end_px <= content_y_px);
        if idx < all_rows.len() {
            let row = &all_rows[idx];
            if content_y_px >= row.y_start_px && content_y_px < row.y_end_px {
                return Ok(Some(row.clone()));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
