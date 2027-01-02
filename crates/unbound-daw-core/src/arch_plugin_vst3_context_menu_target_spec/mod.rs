use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItemFlags {
    pub is_separator: bool,
    pub is_disabled: bool,
    pub is_checked: bool,
    pub is_group_start: bool,
    pub is_group_end: bool,
}

impl MenuItemFlags {
    pub fn plain() -> Self {
        Self {
            is_separator: false,
            is_disabled: false,
            is_checked: false,
            is_group_start: false,
            is_group_end: false,
        }
    }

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

    pub fn is_structural(&self) -> bool {
        self.is_separator || self.is_group_start || self.is_group_end
    }

    pub fn is_actionable(&self) -> bool {
        !self.is_structural() && !self.is_disabled
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemKind {
    Action,
    Separator,
    GroupStart,
    GroupEnd,
}

impl MenuItemKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Action => "普通动作项",
            Self::Separator => "分隔符",
            Self::GroupStart => "分组起始",
            Self::GroupEnd => "分组结束",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemSpec {
    pub tag: i32,
    pub name: String,
    pub flags: MenuItemFlags,
    pub target_id: Option<String>,
}

impl MenuItemSpec {
    pub fn action(tag: i32, name: &str, flags: MenuItemFlags, target_id: Option<&str>) -> Self {
        Self {
            tag,
            name: name.to_string(),
            flags,
            target_id: target_id.map(|value| value.to_string()),
        }
    }

    pub fn separator(tag: i32) -> Self {
        Self {
            tag,
            name: String::new(),
            flags: MenuItemFlags::separator(),
            target_id: None,
        }
    }

    pub fn group_start(tag: i32, name: &str) -> Self {
        Self {
            tag,
            name: name.to_string(),
            flags: MenuItemFlags::group_start(),
            target_id: None,
        }
    }

    pub fn group_end(tag: i32) -> Self {
        Self {
            tag,
            name: String::new(),
            flags: MenuItemFlags::group_end(),
            target_id: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuTargetRoute {
    pub tag: i32,
    pub target_id: String,
    pub command_id: String,
    pub allow_when_checked: bool,
}

impl MenuTargetRoute {
    pub fn new(tag: i32, target_id: &str, command_id: &str, allow_when_checked: bool) -> Self {
        Self {
            tag,
            target_id: target_id.to_string(),
            command_id: command_id.to_string(),
            allow_when_checked,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuValidationPolicy {
    pub max_group_depth: usize,
    pub require_non_empty_name_for_action: bool,
    pub forbid_empty_group: bool,
    pub forbid_leading_separator: bool,
    pub forbid_trailing_separator: bool,
    pub forbid_consecutive_separators: bool,
    pub forbid_disabled_checked: bool,
    pub require_route_for_action: bool,
}

impl Default for MenuValidationPolicy {
    fn default() -> Self {
        Self {
            max_group_depth: 4,
            require_non_empty_name_for_action: true,
            forbid_empty_group: true,
            forbid_leading_separator: true,
            forbid_trailing_separator: true,
            forbid_consecutive_separators: true,
            forbid_disabled_checked: true,
            require_route_for_action: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuValidationError {
    EmptyMenu,
    NegativeItemTag {
        tag: i32,
    },
    DuplicateItemTag {
        tag: i32,
    },
    EmptyItemName {
        tag: i32,
    },
    UnexpectedNameOnSeparator {
        tag: i32,
    },
    GroupDepthExceeded {
        tag: i32,
        depth: usize,
        max_depth: usize,
    },
    UnmatchedGroupEnd {
        tag: i32,
    },
    UnclosedGroup {
        unclosed_count: usize,
    },
    EmptyGroup {
        start_tag: i32,
    },
    SeparatorAtStart {
        tag: i32,
        depth: usize,
    },
    SeparatorAtEnd {
        tag: i32,
        depth: usize,
    },
    ConsecutiveSeparator {
        tag: i32,
        prev_tag: i32,
    },
    InvalidFlagCombination {
        tag: i32,
        reason: String,
    },
    DisabledAndCheckedConflict {
        tag: i32,
    },
    DuplicateRouteTag {
        tag: i32,
    },
    RouteMissingTargetId {
        tag: i32,
    },
    RouteMissingCommandId {
        tag: i32,
    },
    RouteTargetUnknownItem {
        tag: i32,
    },
    RouteOnNonActionItem {
        tag: i32,
        kind: MenuItemKind,
    },
    RouteTargetMismatch {
        tag: i32,
        item_target: String,
        route_target: String,
    },
    MissingRouteForAction {
        tag: i32,
    },
    TargetNotRegistered {
        target_id: String,
    },
    DispatchItemNotFound {
        tag: i32,
    },
    DispatchItemDisabled {
        tag: i32,
    },
    DispatchItemNotActionable {
        tag: i32,
        kind: MenuItemKind,
    },
    DispatchCheckedBlocked {
        tag: i32,
    },
}

impl fmt::Display for MenuValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMenu => write!(f, "上下文菜单不能为空"),
            Self::NegativeItemTag { tag } => {
                write!(f, "菜单项标识不能为负数：{tag}")
            }
            Self::DuplicateItemTag { tag } => {
                write!(f, "检测到重复的菜单项标识：{tag}")
            }
            Self::EmptyItemName { tag } => {
                write!(f, "菜单项 {tag} 的显示名称不能为空")
            }
            Self::UnexpectedNameOnSeparator { tag } => {
                write!(f, "分隔符菜单项 {tag} 不允许设置显示名称")
            }
            Self::GroupDepthExceeded {
                tag,
                depth,
                max_depth,
            } => {
                write!(
                    f,
                    "分组起始项 {tag} 导致嵌套深度 {depth} 超过上限 {max_depth}"
                )
            }
            Self::UnmatchedGroupEnd { tag } => {
                write!(f, "分组结束项 {tag} 缺少对应的分组起始项")
            }
            Self::UnclosedGroup { unclosed_count } => {
                write!(f, "存在 {unclosed_count} 个未闭合的菜单分组")
            }
            Self::EmptyGroup { start_tag } => {
                write!(f, "分组起始项 {start_tag} 对应的分组不能为空")
            }
            Self::SeparatorAtStart { tag, depth } => {
                write!(f, "层级 {depth} 的开头不允许出现分隔符 {tag}")
            }
            Self::SeparatorAtEnd { tag, depth } => {
                write!(f, "层级 {depth} 的末尾不允许出现分隔符 {tag}")
            }
            Self::ConsecutiveSeparator { tag, prev_tag } => {
                write!(f, "不允许连续出现分隔符：{prev_tag} 与 {tag}")
            }
            Self::InvalidFlagCombination { tag, reason } => {
                write!(f, "菜单项 {tag} 标志组合非法：{reason}")
            }
            Self::DisabledAndCheckedConflict { tag } => {
                write!(f, "菜单项 {tag} 不允许同时设置禁用与勾选标志")
            }
            Self::DuplicateRouteTag { tag } => {
                write!(f, "菜单项 {tag} 存在重复的回调路由注册")
            }
            Self::RouteMissingTargetId { tag } => {
                write!(f, "菜单项 {tag} 的回调路由缺少目标处理器标识")
            }
            Self::RouteMissingCommandId { tag } => {
                write!(f, "菜单项 {tag} 的回调路由缺少命令标识")
            }
            Self::RouteTargetUnknownItem { tag } => {
                write!(f, "回调路由指向不存在的菜单项标识：{tag}")
            }
            Self::RouteOnNonActionItem { tag, kind } => {
                write!(
                    f,
                    "不允许为{}类型的菜单项 {tag} 注册回调路由",
                    kind.label_zh()
                )
            }
            Self::RouteTargetMismatch {
                tag,
                item_target,
                route_target,
            } => {
                write!(
                    f,
                    "菜单项 {tag} 声明的目标处理器 {item_target} 与路由目标 {route_target} 不一致"
                )
            }
            Self::MissingRouteForAction { tag } => {
                write!(f, "普通动作项 {tag} 缺少有效的目标回调路由")
            }
            Self::TargetNotRegistered { target_id } => {
                write!(f, "回调目标处理器未注册：{target_id}")
            }
            Self::DispatchItemNotFound { tag } => {
                write!(f, "执行回调失败：未找到菜单项标识 {tag}")
            }
            Self::DispatchItemDisabled { tag } => {
                write!(f, "执行回调失败：菜单项 {tag} 处于禁用状态")
            }
            Self::DispatchItemNotActionable { tag, kind } => {
                write!(
                    f,
                    "执行回调失败：菜单项 {tag} 类型为{}，不可执行回调",
                    kind.label_zh()
                )
            }
            Self::DispatchCheckedBlocked { tag } => {
                write!(f, "执行回调失败：菜单项 {tag} 已勾选且路由禁止重复触发")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupFrame {
    start_tag: i32,
    entry_count: usize,
    last_item: Option<(MenuItemKind, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedContextMenu {
    items: BTreeMap<i32, MenuItemSpec>,
    item_kinds: BTreeMap<i32, MenuItemKind>,
    routes: BTreeMap<i32, MenuTargetRoute>,
    max_observed_depth: usize,
    action_count: usize,
    separator_count: usize,
    group_count: usize,
}

impl ValidatedContextMenu {
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn action_count(&self) -> usize {
        self.action_count
    }

    pub fn separator_count(&self) -> usize {
        self.separator_count
    }

    pub fn group_count(&self) -> usize {
        self.group_count
    }

    pub fn max_observed_depth(&self) -> usize {
        self.max_observed_depth
    }

    pub fn item_for_tag(&self, tag: i32) -> Option<&MenuItemSpec> {
        self.items.get(&tag)
    }

    pub fn route_for_tag(&self, tag: i32) -> Option<&MenuTargetRoute> {
        self.routes.get(&tag)
    }

    pub fn resolve_dispatch(&self, tag: i32) -> Result<&MenuTargetRoute, MenuValidationError> {
        let item = match self.items.get(&tag) {
            Some(found) => found,
            None => return Err(MenuValidationError::DispatchItemNotFound { tag }),
        };
        let kind = match self.item_kinds.get(&tag) {
            Some(found) => *found,
            None => return Err(MenuValidationError::DispatchItemNotFound { tag }),
        };
        if kind != MenuItemKind::Action {
            return Err(MenuValidationError::DispatchItemNotActionable { tag, kind });
        }
        if item.flags.is_disabled {
            return Err(MenuValidationError::DispatchItemDisabled { tag });
        }
        let route = match self.routes.get(&tag) {
            Some(found) => found,
            None => return Err(MenuValidationError::MissingRouteForAction { tag }),
        };
        if item.flags.is_checked && !route.allow_when_checked {
            return Err(MenuValidationError::DispatchCheckedBlocked { tag });
        }
        Ok(route)
    }
}

pub fn classify_item(item: &MenuItemSpec) -> Result<MenuItemKind, MenuValidationError> {
    let flags = item.flags;
    let tag = item.tag;
    let structural_count = usize::from(flags.is_separator)
        + usize::from(flags.is_group_start)
        + usize::from(flags.is_group_end);
    if structural_count > 1 {
        return Err(MenuValidationError::InvalidFlagCombination {
            tag,
            reason: "分隔符、分组起始与分组结束标志不能同时启用".to_string(),
        });
    }
    if flags.is_separator {
        if flags.is_checked {
            return Err(MenuValidationError::InvalidFlagCombination {
                tag,
                reason: "分隔符不能设置为勾选状态".to_string(),
            });
        }
        return Ok(MenuItemKind::Separator);
    }
    if flags.is_group_start {
        if flags.is_checked {
            return Err(MenuValidationError::InvalidFlagCombination {
                tag,
                reason: "分组起始项不能设置为勾选状态".to_string(),
            });
        }
        return Ok(MenuItemKind::GroupStart);
    }
    if flags.is_group_end {
        if flags.is_checked {
            return Err(MenuValidationError::InvalidFlagCombination {
                tag,
                reason: "分组结束项不能设置为勾选状态".to_string(),
            });
        }
        return Ok(MenuItemKind::GroupEnd);
    }
    Ok(MenuItemKind::Action)
}

pub fn validate_context_menu_strict(
    items: &[MenuItemSpec],
    routes: &[MenuTargetRoute],
    registered_targets: &BTreeSet<String>,
) -> Result<ValidatedContextMenu, Vec<MenuValidationError>> {
    validate_context_menu(
        items,
        routes,
        registered_targets,
        &MenuValidationPolicy::default(),
    )
}

pub fn validate_context_menu(
    items: &[MenuItemSpec],
    routes: &[MenuTargetRoute],
    registered_targets: &BTreeSet<String>,
    policy: &MenuValidationPolicy,
) -> Result<ValidatedContextMenu, Vec<MenuValidationError>> {
    let mut errors = Vec::new();
    if items.is_empty() {
        errors.push(MenuValidationError::EmptyMenu);
        return Err(errors);
    }

    let mut seen_tags = BTreeSet::new();
    let mut item_map = BTreeMap::new();
    let mut kind_map = BTreeMap::new();
    let mut stack = vec![GroupFrame {
        start_tag: 0,
        entry_count: 0,
        last_item: None,
    }];
    let mut max_observed_depth = 0usize;
    let mut action_count = 0usize;
    let mut separator_count = 0usize;
    let mut group_count = 0usize;

    for item in items {
        if item.tag < 0 {
            errors.push(MenuValidationError::NegativeItemTag { tag: item.tag });
        }
        if !seen_tags.insert(item.tag) {
            errors.push(MenuValidationError::DuplicateItemTag { tag: item.tag });
        }

        let kind = match classify_item(item) {
            Ok(resolved) => resolved,
            Err(err) => {
                errors.push(err);
                continue;
            }
        };

        if policy.forbid_disabled_checked && item.flags.is_disabled && item.flags.is_checked {
            errors.push(MenuValidationError::DisabledAndCheckedConflict { tag: item.tag });
        }

        let current_depth = stack.len().saturating_sub(1);
        match kind {
            MenuItemKind::Separator => {
                separator_count += 1;
                if !item.name.trim().is_empty() {
                    errors.push(MenuValidationError::UnexpectedNameOnSeparator { tag: item.tag });
                }
                if let Some(frame) = stack.last_mut() {
                    if policy.forbid_leading_separator && frame.entry_count == 0 {
                        errors.push(MenuValidationError::SeparatorAtStart {
                            tag: item.tag,
                            depth: current_depth,
                        });
                    } else if policy.forbid_consecutive_separators
                        && let Some((MenuItemKind::Separator, prev_tag)) = frame.last_item
                    {
                        errors.push(MenuValidationError::ConsecutiveSeparator {
                            tag: item.tag,
                            prev_tag,
                        });
                    }
                    frame.entry_count += 1;
                    frame.last_item = Some((MenuItemKind::Separator, item.tag));
                }
            }
            MenuItemKind::GroupStart => {
                group_count += 1;
                if policy.require_non_empty_name_for_action && item.name.trim().is_empty() {
                    errors.push(MenuValidationError::EmptyItemName { tag: item.tag });
                }
                if let Some(frame) = stack.last_mut() {
                    frame.entry_count += 1;
                    frame.last_item = Some((MenuItemKind::GroupStart, item.tag));
                }
                let next_depth = current_depth + 1;
                if next_depth > max_observed_depth {
                    max_observed_depth = next_depth;
                }
                if next_depth > policy.max_group_depth {
                    errors.push(MenuValidationError::GroupDepthExceeded {
                        tag: item.tag,
                        depth: next_depth,
                        max_depth: policy.max_group_depth,
                    });
                }
                stack.push(GroupFrame {
                    start_tag: item.tag,
                    entry_count: 0,
                    last_item: None,
                });
            }
            MenuItemKind::GroupEnd => {
                if stack.len() <= 1 {
                    errors.push(MenuValidationError::UnmatchedGroupEnd { tag: item.tag });
                } else if let Some(closed) = stack.pop() {
                    if policy.forbid_empty_group && closed.entry_count == 0 {
                        errors.push(MenuValidationError::EmptyGroup {
                            start_tag: closed.start_tag,
                        });
                    }
                    if policy.forbid_trailing_separator
                        && let Some((MenuItemKind::Separator, sep_tag)) = closed.last_item
                    {
                        errors.push(MenuValidationError::SeparatorAtEnd {
                            tag: sep_tag,
                            depth: current_depth,
                        });
                    }
                    if let Some(parent) = stack.last_mut() {
                        parent.last_item = Some((MenuItemKind::GroupEnd, item.tag));
                    }
                }
            }
            MenuItemKind::Action => {
                action_count += 1;
                if policy.require_non_empty_name_for_action && item.name.trim().is_empty() {
                    errors.push(MenuValidationError::EmptyItemName { tag: item.tag });
                }
                if let Some(frame) = stack.last_mut() {
                    frame.entry_count += 1;
                    frame.last_item = Some((MenuItemKind::Action, item.tag));
                }
            }
        }

        item_map.entry(item.tag).or_insert_with(|| item.clone());
        kind_map.entry(item.tag).or_insert(kind);
    }

    if stack.len() > 1 {
        errors.push(MenuValidationError::UnclosedGroup {
            unclosed_count: stack.len() - 1,
        });
    } else if let Some(root) = stack.first()
        && policy.forbid_trailing_separator
        && let Some((MenuItemKind::Separator, sep_tag)) = root.last_item
    {
        errors.push(MenuValidationError::SeparatorAtEnd {
            tag: sep_tag,
            depth: 0,
        });
    }

    let mut route_map = BTreeMap::new();
    for route in routes {
        if route.target_id.trim().is_empty() {
            errors.push(MenuValidationError::RouteMissingTargetId { tag: route.tag });
        } else if !registered_targets.contains(&route.target_id) {
            errors.push(MenuValidationError::TargetNotRegistered {
                target_id: route.target_id.clone(),
            });
        }
        if route.command_id.trim().is_empty() {
            errors.push(MenuValidationError::RouteMissingCommandId { tag: route.tag });
        }
        if route_map.contains_key(&route.tag) {
            errors.push(MenuValidationError::DuplicateRouteTag { tag: route.tag });
            continue;
        }
        match kind_map.get(&route.tag) {
            None => {
                errors.push(MenuValidationError::RouteTargetUnknownItem { tag: route.tag });
            }
            Some(kind) if *kind != MenuItemKind::Action => {
                errors.push(MenuValidationError::RouteOnNonActionItem {
                    tag: route.tag,
                    kind: *kind,
                });
            }
            Some(_) => {
                if let Some(item) = item_map.get(&route.tag)
                    && let Some(item_target) = &item.target_id
                    && item_target != &route.target_id
                {
                    errors.push(MenuValidationError::RouteTargetMismatch {
                        tag: route.tag,
                        item_target: item_target.clone(),
                        route_target: route.target_id.clone(),
                    });
                }
            }
        }
        route_map.insert(route.tag, route.clone());
    }

    if policy.require_route_for_action {
        for (tag, kind) in &kind_map {
            if *kind == MenuItemKind::Action && !route_map.contains_key(tag) {
                errors.push(MenuValidationError::MissingRouteForAction { tag: *tag });
            }
        }
    }

    if errors.is_empty() {
        Ok(ValidatedContextMenu {
            items: item_map,
            item_kinds: kind_map,
            routes: route_map,
            max_observed_depth,
            action_count,
            separator_count,
            group_count,
        })
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests;
