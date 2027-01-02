use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MenuItemTag(pub i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MenuSessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MenuItemFlags {
    pub is_separator: bool,
    pub is_disabled: bool,
    pub is_checked: bool,
    pub is_group_start: bool,
    pub is_group_end: bool,
}

impl Default for MenuItemFlags {
    fn default() -> Self {
        Self {
            is_separator: false,
            is_disabled: false,
            is_checked: false,
            is_group_start: false,
            is_group_end: false,
        }
    }
}

impl MenuItemFlags {
    pub fn separator() -> Self {
        Self {
            is_separator: true,
            is_disabled: false,
            is_checked: false,
            is_group_start: false,
            is_group_end: false,
        }
    }

    pub fn disabled() -> Self {
        Self {
            is_separator: false,
            is_disabled: true,
            is_checked: false,
            is_group_start: false,
            is_group_end: false,
        }
    }

    pub fn checked() -> Self {
        Self {
            is_separator: false,
            is_disabled: false,
            is_checked: true,
            is_group_start: false,
            is_group_end: false,
        }
    }

    pub fn group_start() -> Self {
        Self {
            is_separator: false,
            is_disabled: false,
            is_checked: false,
            is_group_start: true,
            is_group_end: false,
        }
    }

    pub fn group_end() -> Self {
        Self {
            is_separator: false,
            is_disabled: false,
            is_checked: false,
            is_group_start: false,
            is_group_end: true,
        }
    }

    pub fn to_vst3_bitmask(self) -> i32 {
        let mut mask = 0_i32;
        if self.is_separator {
            mask |= 1 << 0;
        }
        if self.is_disabled {
            mask |= 1 << 1;
        }
        if self.is_checked {
            mask |= 1 << 2;
        }
        if self.is_group_start {
            mask |= 1 << 3;
        }
        if self.is_group_end {
            mask |= 1 << 4;
        }
        mask
    }

    pub fn from_vst3_bitmask(mask: i32) -> Self {
        Self {
            is_separator: (mask & (1 << 0)) != 0,
            is_disabled: (mask & (1 << 1)) != 0,
            is_checked: (mask & (1 << 2)) != 0,
            is_group_start: (mask & (1 << 3)) != 0,
            is_group_end: (mask & (1 << 4)) != 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HostMenuAction {
    ShowAutomationLane,
    ToggleMidiLearn,
    UnbindMidiLearn,
    ResetToDefault,
    CopyParameterValue,
    PasteParameterValue,
    EditNumericValue,
    ShowParameterInfo,
    CustomAction(u32),
}

impl HostMenuAction {
    pub fn default_label(self) -> &'static str {
        match self {
            Self::ShowAutomationLane => "显示自动化包络",
            Self::ToggleMidiLearn => "启用 MIDI 学习",
            Self::UnbindMidiLearn => "解除 MIDI 绑定",
            Self::ResetToDefault => "重置为默认值",
            Self::CopyParameterValue => "复制参数数值",
            Self::PasteParameterValue => "粘贴参数数值",
            Self::EditNumericValue => "输入精确数值",
            Self::ShowParameterInfo => "查看参数详情",
            Self::CustomAction(_) => "自定义宿主操作",
        }
    }

    pub fn tag_offset(self) -> i32 {
        match self {
            Self::ShowAutomationLane => 0,
            Self::ToggleMidiLearn => 1,
            Self::UnbindMidiLearn => 2,
            Self::ResetToDefault => 3,
            Self::CopyParameterValue => 4,
            Self::PasteParameterValue => 5,
            Self::EditNumericValue => 6,
            Self::ShowParameterInfo => 7,
            Self::CustomAction(code) => 100_i32.saturating_add((code & 0x0FFF) as i32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContextMenuItemOrigin {
    PluginProvided,
    HostInjected {
        action: HostMenuAction,
        param_id: Option<ParamId>,
    },
    Separator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuItem {
    pub tag: MenuItemTag,
    pub name: String,
    pub flags: MenuItemFlags,
    pub origin: ContextMenuItemOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ViewportBounds {
    pub fn validate(self) -> Result<Self, ContextMenuSpecError> {
        if self.right <= self.left || self.bottom <= self.top {
            return Err(ContextMenuSpecError::InvalidViewportBounds);
        }
        Ok(self)
    }

    pub fn clamp_popup(
        self,
        anchor: MenuPoint,
        menu_width: i32,
        menu_height: i32,
    ) -> Result<MenuPoint, ContextMenuSpecError> {
        let valid = self.validate()?;
        if menu_width < 0 || menu_height < 0 {
            return Err(ContextMenuSpecError::InvalidMenuSize);
        }
        let max_x = valid.right.saturating_sub(menu_width).max(valid.left);
        let max_y = valid.bottom.saturating_sub(menu_height).max(valid.top);
        Ok(MenuPoint {
            x: anchor.x.clamp(valid.left, max_x),
            y: anchor.y.clamp(valid.top, max_y),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterContext {
    pub param_id: ParamId,
    pub display_title: String,
    pub units: String,
    pub normalized_value: f64,
    pub default_normalized_value: f64,
    pub is_automatable: bool,
    pub is_read_only: bool,
    pub is_bypass: bool,
    pub has_midi_mapping: bool,
    pub has_clipboard_value: bool,
}

impl ParameterContext {
    pub fn validate(&self, limits: &MenuLimits) -> Result<(), ContextMenuSpecError> {
        if self.display_title.trim().is_empty() {
            return Err(ContextMenuSpecError::EmptyParameterTitle);
        }
        if self.display_title.len() > limits.max_title_bytes {
            return Err(ContextMenuSpecError::TitleTooLong {
                max_bytes: limits.max_title_bytes,
                actual_bytes: self.display_title.len(),
            });
        }
        if self.units.len() > limits.max_title_bytes {
            return Err(ContextMenuSpecError::TitleTooLong {
                max_bytes: limits.max_title_bytes,
                actual_bytes: self.units.len(),
            });
        }
        if !self.normalized_value.is_finite() || !(0.0..=1.0).contains(&self.normalized_value) {
            return Err(ContextMenuSpecError::InvalidNormalizedValue {
                param_id: self.param_id.0,
            });
        }
        if !self.default_normalized_value.is_finite()
            || !(0.0..=1.0).contains(&self.default_normalized_value)
        {
            return Err(ContextMenuSpecError::InvalidNormalizedValue {
                param_id: self.param_id.0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuLimits {
    pub max_items: usize,
    pub max_group_depth: usize,
    pub max_title_bytes: usize,
    pub host_tag_base: i32,
    pub host_tag_end: i32,
}

impl Default for MenuLimits {
    fn default() -> Self {
        Self {
            max_items: 128,
            max_group_depth: 8,
            max_title_bytes: 128,
            host_tag_base: 0x10000,
            host_tag_end: 0x1FFFF,
        }
    }
}

impl MenuLimits {
    pub fn validate(self) -> Result<Self, ContextMenuSpecError> {
        if self.max_items == 0 || self.max_group_depth == 0 || self.max_title_bytes == 0 {
            return Err(ContextMenuSpecError::InvalidLimits);
        }
        if self.host_tag_end <= self.host_tag_base {
            return Err(ContextMenuSpecError::InvalidLimits);
        }
        Ok(self)
    }

    pub fn is_host_tag_reserved(self, tag: MenuItemTag) -> bool {
        tag.0 >= self.host_tag_base && tag.0 <= self.host_tag_end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuSessionState {
    Opened,
    Dispatched,
    Dismissed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSnapshotSummary {
    pub total_items: usize,
    pub plugin_items: usize,
    pub host_items: usize,
    pub separator_count: usize,
    pub enabled_count: usize,
    pub disabled_count: usize,
    pub max_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuSnapshot {
    pub session_id: MenuSessionId,
    pub param_id: Option<ParamId>,
    pub popup_point: MenuPoint,
    pub state: MenuSessionState,
    pub items: Vec<ContextMenuItem>,
}

impl ContextMenuSnapshot {
    pub fn summarize(&self) -> MenuSnapshotSummary {
        let mut plugin_items = 0_usize;
        let mut host_items = 0_usize;
        let mut separator_count = 0_usize;
        let mut enabled_count = 0_usize;
        let mut disabled_count = 0_usize;
        let mut depth = 0_usize;
        let mut max_depth = 0_usize;

        for item in &self.items {
            if item.flags.is_group_start {
                depth = depth.saturating_add(1);
                if depth > max_depth {
                    max_depth = depth;
                }
            }
            if item.flags.is_separator {
                separator_count = separator_count.saturating_add(1);
            } else {
                match item.origin {
                    ContextMenuItemOrigin::PluginProvided => {
                        plugin_items = plugin_items.saturating_add(1);
                    }
                    ContextMenuItemOrigin::HostInjected { .. } => {
                        host_items = host_items.saturating_add(1);
                    }
                    ContextMenuItemOrigin::Separator => {
                        separator_count = separator_count.saturating_add(1);
                    }
                }
                if item.flags.is_disabled {
                    disabled_count = disabled_count.saturating_add(1);
                } else {
                    enabled_count = enabled_count.saturating_add(1);
                }
            }
            if item.flags.is_group_end {
                depth = depth.saturating_sub(1);
            }
        }

        MenuSnapshotSummary {
            total_items: self.items.len(),
            plugin_items,
            host_items,
            separator_count,
            enabled_count,
            disabled_count,
            max_depth,
        }
    }

    pub fn find_by_tag(&self, tag: MenuItemTag) -> Option<&ContextMenuItem> {
        self.items
            .iter()
            .find(|item| item.tag == tag && !item.flags.is_separator)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedMenuAction {
    PluginTarget {
        session_id: MenuSessionId,
        tag: MenuItemTag,
        param_id: Option<ParamId>,
    },
    HostTarget {
        session_id: MenuSessionId,
        action: HostMenuAction,
        param_id: Option<ParamId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuSpecError {
    InvalidLimits,
    InvalidViewportBounds,
    InvalidMenuSize,
    EmptyParameterTitle,
    EmptyMenuItemName,
    TitleTooLong {
        max_bytes: usize,
        actual_bytes: usize,
    },
    InvalidNormalizedValue {
        param_id: u32,
    },
    InvalidSeparatorFlags,
    GroupDepthExceeded {
        max_depth: usize,
    },
    UnbalancedGroupNesting,
    ItemLimitExceeded {
        max_items: usize,
        actual_items: usize,
    },
    DuplicateMenuTag {
        tag: i32,
    },
    ReservedHostTagCollision {
        tag: i32,
    },
    HostTagOutOfRange {
        tag: i32,
    },
    SessionAlreadyExists {
        session_id: u64,
    },
    SessionNotFound {
        session_id: u64,
    },
    SessionClosed {
        session_id: u64,
    },
    ParameterNotFound {
        param_id: u32,
    },
    MenuItemNotFound {
        tag: i32,
    },
    MenuItemDisabled {
        tag: i32,
    },
    CannotExecuteSeparator {
        tag: i32,
    },
}

impl fmt::Display for ContextMenuSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimits => write!(f, "上下文菜单限制参数无效"),
            Self::InvalidViewportBounds => write!(f, "视口边界坐标无效"),
            Self::InvalidMenuSize => write!(f, "菜单宽高尺寸无效"),
            Self::EmptyParameterTitle => write!(f, "参数标题不能为空"),
            Self::EmptyMenuItemName => write!(f, "菜单项名称不能为空"),
            Self::TitleTooLong {
                max_bytes,
                actual_bytes,
            } => write!(
                f,
                "标题长度超出限制：允许最多 {max_bytes} 字节，实际 {actual_bytes} 字节"
            ),
            Self::InvalidNormalizedValue { param_id } => {
                write!(f, "参数 {param_id} 的归一化数值必须在 0.0 到 1.0 之间")
            }
            Self::InvalidSeparatorFlags => write!(f, "分隔线菜单项不能同时标记为选中或分组边界"),
            Self::GroupDepthExceeded { max_depth } => {
                write!(f, "菜单分组嵌套深度超出上限：{max_depth}")
            }
            Self::UnbalancedGroupNesting => write!(f, "菜单分组起始与结束标记不平衡"),
            Self::ItemLimitExceeded {
                max_items,
                actual_items,
            } => write!(
                f,
                "菜单项数量超出上限：允许最多 {max_items} 项，实际 {actual_items} 项"
            ),
            Self::DuplicateMenuTag { tag } => write!(f, "检测到重复的菜单项标签：{tag}"),
            Self::ReservedHostTagCollision { tag } => {
                write!(f, "插件菜单项标签 {tag} 与宿主保留区间冲突")
            }
            Self::HostTagOutOfRange { tag } => {
                write!(f, "宿主注入菜单项标签 {tag} 超出保留区间")
            }
            Self::SessionAlreadyExists { session_id } => {
                write!(f, "上下文菜单会话 {session_id} 已存在")
            }
            Self::SessionNotFound { session_id } => {
                write!(f, "未找到上下文菜单会话 {session_id}")
            }
            Self::SessionClosed { session_id } => {
                write!(f, "上下文菜单会话 {session_id} 已结束")
            }
            Self::ParameterNotFound { param_id } => {
                write!(f, "未定位到目标参数：{param_id}")
            }
            Self::MenuItemNotFound { tag } => write!(f, "未找到菜单项标签：{tag}"),
            Self::MenuItemDisabled { tag } => write!(f, "菜单项 {tag} 处于禁用状态，无法执行"),
            Self::CannotExecuteSeparator { tag } => {
                write!(f, "分隔线菜单项 {tag} 不支持执行操作")
            }
        }
    }
}

impl std::error::Error for ContextMenuSpecError {}

#[derive(Debug, Clone)]
pub struct ContextMenuRegistry {
    limits: MenuLimits,
    parameters: BTreeMap<ParamId, ParameterContext>,
    sessions: BTreeMap<MenuSessionId, ContextMenuSnapshot>,
    next_session_id: u64,
}

impl Default for ContextMenuRegistry {
    fn default() -> Self {
        Self {
            limits: MenuLimits::default(),
            parameters: BTreeMap::new(),
            sessions: BTreeMap::new(),
            next_session_id: 1,
        }
    }
}

impl ContextMenuRegistry {
    pub fn new(limits: MenuLimits) -> Result<Self, ContextMenuSpecError> {
        let valid_limits = limits.validate()?;
        Ok(Self {
            limits: valid_limits,
            parameters: BTreeMap::new(),
            sessions: BTreeMap::new(),
            next_session_id: 1,
        })
    }

    pub fn limits(&self) -> MenuLimits {
        self.limits
    }

    pub fn register_parameter(
        &mut self,
        ctx: ParameterContext,
    ) -> Result<(), ContextMenuSpecError> {
        ctx.validate(&self.limits)?;
        self.parameters.insert(ctx.param_id, ctx);
        Ok(())
    }

    pub fn locate_parameter(
        &self,
        param_id: ParamId,
    ) -> Result<&ParameterContext, ContextMenuSpecError> {
        self.parameters
            .get(&param_id)
            .ok_or(ContextMenuSpecError::ParameterNotFound {
                param_id: param_id.0,
            })
    }

    pub fn build_host_items_for_param(
        &self,
        param_id: ParamId,
        extra_actions: &[HostMenuAction],
    ) -> Result<Vec<ContextMenuItem>, ContextMenuSpecError> {
        let param = self.locate_parameter(param_id)?;
        let mut actions = vec![
            HostMenuAction::ShowAutomationLane,
            HostMenuAction::ToggleMidiLearn,
            HostMenuAction::UnbindMidiLearn,
            HostMenuAction::ResetToDefault,
            HostMenuAction::CopyParameterValue,
            HostMenuAction::PasteParameterValue,
            HostMenuAction::EditNumericValue,
            HostMenuAction::ShowParameterInfo,
        ];
        for action in extra_actions {
            if !actions.contains(action) {
                actions.push(*action);
            }
        }

        let mut items = Vec::with_capacity(actions.len());
        let mut used_tags = BTreeSet::new();

        for action in actions {
            if matches!(action, HostMenuAction::ShowAutomationLane) && !param.is_automatable {
                continue;
            }
            let raw_tag = self
                .limits
                .host_tag_base
                .saturating_add(action.tag_offset());
            let tag = MenuItemTag(raw_tag);
            if !self.limits.is_host_tag_reserved(tag) {
                return Err(ContextMenuSpecError::HostTagOutOfRange { tag: tag.0 });
            }
            if !used_tags.insert(tag.0) {
                return Err(ContextMenuSpecError::DuplicateMenuTag { tag: tag.0 });
            }

            let is_disabled = match action {
                HostMenuAction::ShowAutomationLane => !param.is_automatable,
                HostMenuAction::ToggleMidiLearn => param.is_read_only || param.is_bypass,
                HostMenuAction::UnbindMidiLearn => !param.has_midi_mapping,
                HostMenuAction::ResetToDefault => param.is_read_only,
                HostMenuAction::CopyParameterValue => false,
                HostMenuAction::PasteParameterValue => {
                    param.is_read_only || !param.has_clipboard_value
                }
                HostMenuAction::EditNumericValue => param.is_read_only,
                HostMenuAction::ShowParameterInfo => false,
                HostMenuAction::CustomAction(_) => false,
            };

            items.push(ContextMenuItem {
                tag,
                name: action.default_label().to_string(),
                flags: if is_disabled {
                    MenuItemFlags::disabled()
                } else {
                    MenuItemFlags::default()
                },
                origin: ContextMenuItemOrigin::HostInjected {
                    action,
                    param_id: Some(param_id),
                },
            });
        }

        Ok(items)
    }

    pub fn validate_plugin_items(
        &self,
        plugin_items: &[ContextMenuItem],
    ) -> Result<(), ContextMenuSpecError> {
        let mut seen_tags = BTreeSet::new();
        let mut depth = 0_usize;

        for item in plugin_items {
            if item.flags.is_separator {
                if item.flags.is_checked || item.flags.is_group_start || item.flags.is_group_end {
                    return Err(ContextMenuSpecError::InvalidSeparatorFlags);
                }
                continue;
            }
            if item.name.trim().is_empty() {
                return Err(ContextMenuSpecError::EmptyMenuItemName);
            }
            if item.name.len() > self.limits.max_title_bytes {
                return Err(ContextMenuSpecError::TitleTooLong {
                    max_bytes: self.limits.max_title_bytes,
                    actual_bytes: item.name.len(),
                });
            }
            if self.limits.is_host_tag_reserved(item.tag) {
                return Err(ContextMenuSpecError::ReservedHostTagCollision { tag: item.tag.0 });
            }
            if !seen_tags.insert(item.tag.0) {
                return Err(ContextMenuSpecError::DuplicateMenuTag { tag: item.tag.0 });
            }
            if item.flags.is_group_start {
                depth = depth.saturating_add(1);
                if depth > self.limits.max_group_depth {
                    return Err(ContextMenuSpecError::GroupDepthExceeded {
                        max_depth: self.limits.max_group_depth,
                    });
                }
            }
            if item.flags.is_group_end {
                if depth == 0 {
                    return Err(ContextMenuSpecError::UnbalancedGroupNesting);
                }
                depth -= 1;
            }
        }

        if depth != 0 {
            return Err(ContextMenuSpecError::UnbalancedGroupNesting);
        }

        Ok(())
    }

    fn normalize_separators(
        raw_items: Vec<ContextMenuItem>,
        separator_tag_start: i32,
    ) -> Vec<ContextMenuItem> {
        let mut result: Vec<ContextMenuItem> = Vec::with_capacity(raw_items.len());
        let mut next_sep_tag = separator_tag_start;

        for item in raw_items {
            if item.flags.is_separator {
                let is_empty = result.is_empty();
                let prev_is_sep = result.last().is_some_and(|last| last.flags.is_separator);
                if is_empty || prev_is_sep {
                    continue;
                }
                result.push(ContextMenuItem {
                    tag: MenuItemTag(next_sep_tag),
                    name: String::new(),
                    flags: MenuItemFlags::separator(),
                    origin: ContextMenuItemOrigin::Separator,
                });
                next_sep_tag = next_sep_tag.saturating_sub(1);
            } else {
                result.push(item);
            }
        }

        while result.last().is_some_and(|last| last.flags.is_separator) {
            result.pop();
        }

        result
    }

    pub fn open_session(
        &mut self,
        param_id: Option<ParamId>,
        plugin_items: &[ContextMenuItem],
        extra_actions: &[HostMenuAction],
        anchor: MenuPoint,
        viewport: ViewportBounds,
        menu_width: i32,
        menu_height: i32,
    ) -> Result<MenuSessionId, ContextMenuSpecError> {
        self.validate_plugin_items(plugin_items)?;
        let popup_point = viewport.clamp_popup(anchor, menu_width, menu_height)?;

        let mut combined = Vec::new();
        combined.extend(plugin_items.iter().cloned());

        if let Some(pid) = param_id {
            let host_items = self.build_host_items_for_param(pid, extra_actions)?;
            if !host_items.is_empty() {
                if !combined.is_empty() {
                    combined.push(ContextMenuItem {
                        tag: MenuItemTag(-1),
                        name: String::new(),
                        flags: MenuItemFlags::separator(),
                        origin: ContextMenuItemOrigin::Separator,
                    });
                }
                combined.extend(host_items);
            }
        }

        let items = Self::normalize_separators(combined, -1);
        if items.len() > self.limits.max_items {
            return Err(ContextMenuSpecError::ItemLimitExceeded {
                max_items: self.limits.max_items,
                actual_items: items.len(),
            });
        }

        let session_id = MenuSessionId(self.next_session_id);
        if self.sessions.contains_key(&session_id) {
            return Err(ContextMenuSpecError::SessionAlreadyExists {
                session_id: session_id.0,
            });
        }
        self.next_session_id = self.next_session_id.saturating_add(1);

        let snapshot = ContextMenuSnapshot {
            session_id,
            param_id,
            popup_point,
            state: MenuSessionState::Opened,
            items,
        };
        self.sessions.insert(session_id, snapshot);
        Ok(session_id)
    }

    pub fn session(
        &self,
        session_id: MenuSessionId,
    ) -> Result<&ContextMenuSnapshot, ContextMenuSpecError> {
        self.sessions
            .get(&session_id)
            .ok_or(ContextMenuSpecError::SessionNotFound {
                session_id: session_id.0,
            })
    }

    pub fn execute_item(
        &mut self,
        session_id: MenuSessionId,
        tag: MenuItemTag,
    ) -> Result<ResolvedMenuAction, ContextMenuSpecError> {
        let snapshot =
            self.sessions
                .get_mut(&session_id)
                .ok_or(ContextMenuSpecError::SessionNotFound {
                    session_id: session_id.0,
                })?;

        if snapshot.state != MenuSessionState::Opened {
            return Err(ContextMenuSpecError::SessionClosed {
                session_id: session_id.0,
            });
        }

        let item = snapshot
            .items
            .iter()
            .find(|entry| entry.tag == tag)
            .ok_or(ContextMenuSpecError::MenuItemNotFound { tag: tag.0 })?;

        if item.flags.is_separator {
            return Err(ContextMenuSpecError::CannotExecuteSeparator { tag: tag.0 });
        }
        if item.flags.is_disabled {
            return Err(ContextMenuSpecError::MenuItemDisabled { tag: tag.0 });
        }

        let resolved = match item.origin {
            ContextMenuItemOrigin::PluginProvided => ResolvedMenuAction::PluginTarget {
                session_id,
                tag,
                param_id: snapshot.param_id,
            },
            ContextMenuItemOrigin::HostInjected { action, param_id } => {
                ResolvedMenuAction::HostTarget {
                    session_id,
                    action,
                    param_id,
                }
            }
            ContextMenuItemOrigin::Separator => {
                return Err(ContextMenuSpecError::CannotExecuteSeparator { tag: tag.0 });
            }
        };

        snapshot.state = MenuSessionState::Dispatched;
        Ok(resolved)
    }

    pub fn dismiss_session(
        &mut self,
        session_id: MenuSessionId,
    ) -> Result<(), ContextMenuSpecError> {
        let snapshot =
            self.sessions
                .get_mut(&session_id)
                .ok_or(ContextMenuSpecError::SessionNotFound {
                    session_id: session_id.0,
                })?;
        if snapshot.state != MenuSessionState::Opened {
            return Err(ContextMenuSpecError::SessionClosed {
                session_id: session_id.0,
            });
        }
        snapshot.state = MenuSessionState::Dismissed;
        Ok(())
    }

    pub fn active_session_ids(&self) -> BTreeSet<MenuSessionId> {
        self.sessions
            .iter()
            .filter(|(_, snapshot)| snapshot.state == MenuSessionState::Opened)
            .map(|(id, _)| *id)
            .collect()
    }
}

#[cfg(test)]
mod tests;
