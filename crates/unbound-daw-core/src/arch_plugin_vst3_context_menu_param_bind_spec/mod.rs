use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MENU_ITEMS: usize = 64;
const MAX_GROUP_DEPTH: usize = 4;
const MAX_QUICK_CONTROL_SLOTS: usize = 8;
const HOST_TAG_MIN: i32 = 1000;
const HOST_TAG_MAX: i32 = 1999;
const PLUGIN_TAG_MIN: i32 = 2000;
const PLUGIN_TAG_MAX: i32 = 9999;
const MAX_TITLE_CHARS: usize = 64;
const MIN_COORD: i32 = -16384;
const MAX_COORD: i32 = 16384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadKind {
    UiMain,
    AudioRealtime,
    BackgroundWorker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationWriteMode {
    Read,
    Touch,
    Latch,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MenuSessionState {
    Created,
    Populated,
    Presented,
    Invoked,
    Dismissed,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictPolicy {
    RejectConflict,
    ReplaceExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HostActionKind {
    ShowAutomationLane,
    QuickMountAutomation,
    StartMidiLearn,
    ClearMidiBinding,
    AssignQuickControl,
    RemoveQuickControl,
    ToggleAutomationLock,
    CopyParamValue,
    ResetToDefault,
    CustomPluginItem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuItemFlags {
    pub is_separator: bool,
    pub is_disabled: bool,
    pub is_checked: bool,
    pub is_group_start: bool,
    pub is_group_end: bool,
}

impl MenuItemFlags {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn separator() -> Self {
        Self {
            is_separator: true,
            ..Self::default()
        }
    }

    pub fn group_start() -> Self {
        Self {
            is_group_start: true,
            ..Self::default()
        }
    }

    pub fn group_end() -> Self {
        Self {
            is_group_end: true,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemSpec {
    pub tag: i32,
    pub title: String,
    pub action: HostActionKind,
    pub flags: MenuItemFlags,
    pub quick_control_slot: Option<usize>,
    pub target_lane_mode: Option<AutomationWriteMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuAnchor {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDescriptor {
    pub param_id: u32,
    pub title: String,
    pub default_normalized: f64,
    pub current_normalized: f64,
    pub is_automatable: bool,
    pub is_read_only: bool,
    pub is_hidden: bool,
    pub is_bypass: bool,
}

impl ParamDescriptor {
    pub fn is_valid(&self) -> bool {
        self.default_normalized.is_finite()
            && self.current_normalized.is_finite()
            && (0.0..=1.0).contains(&self.default_normalized)
            && (0.0..=1.0).contains(&self.current_normalized)
            && !self.title.trim().is_empty()
            && self.title.chars().count() <= MAX_TITLE_CHARS
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiBinding {
    pub channel: u8,
    pub cc_number: u8,
    pub instance_id: u64,
    pub param_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamKey {
    pub instance_id: u64,
    pub param_id: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationMountRecord {
    pub track_id: u64,
    pub key: ParamKey,
    pub lane_index: u32,
    pub mode: AutomationWriteMode,
    pub locked: bool,
    pub armed: bool,
    pub baseline_normalized: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickControlEntry {
    pub slot: usize,
    pub key: ParamKey,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuSession {
    pub session_id: u64,
    pub track_id: u64,
    pub instance_id: u64,
    pub param_id: u32,
    pub state: MenuSessionState,
    pub anchor: Option<MenuAnchor>,
    pub items: Vec<MenuItemSpec>,
    pub invoked_tag: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostActionEffect {
    AutomationLaneShown {
        track_id: u64,
        key: ParamKey,
        lane_index: u32,
    },
    AutomationQuickMounted {
        record: AutomationMountRecord,
        created_new: bool,
    },
    MidiLearnStarted {
        key: ParamKey,
    },
    MidiBindingCleared {
        key: ParamKey,
        removed: bool,
    },
    QuickControlAssigned {
        slot: usize,
        key: ParamKey,
        replaced_key: Option<ParamKey>,
    },
    QuickControlRemoved {
        slot: usize,
        key: ParamKey,
    },
    AutomationLockToggled {
        key: ParamKey,
        locked: bool,
    },
    ParamValueCopied {
        key: ParamKey,
        normalized_value: f64,
    },
    ParamResetToDefault {
        key: ParamKey,
        default_normalized: f64,
    },
    CustomPluginCallback {
        tag: i32,
        key: ParamKey,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuSpecError {
    InvalidThread {
        actual: ThreadKind,
    },
    ReentrancyForbidden {
        active_session_id: u64,
    },
    UnknownParam {
        instance_id: u64,
        param_id: u32,
    },
    InvalidParamDescriptor {
        param_id: u32,
    },
    ParamHiddenOrUnavailable {
        param_id: u32,
    },
    ParamNotAutomatable {
        param_id: u32,
    },
    ParamReadOnly {
        param_id: u32,
    },
    SessionNotFound {
        session_id: u64,
    },
    InvalidSessionState {
        session_id: u64,
        state: MenuSessionState,
        required: MenuSessionState,
    },
    MenuItemLimitExceeded {
        count: usize,
        limit: usize,
    },
    DuplicateMenuTag {
        tag: i32,
    },
    InvalidMenuTagRange {
        tag: i32,
        action: HostActionKind,
    },
    InvalidItemTitle {
        tag: i32,
    },
    InvalidFlagCombination {
        tag: i32,
    },
    GroupNestingExceeded {
        depth: usize,
        limit: usize,
    },
    UnbalancedMenuGroup,
    InvalidAnchorCoordinate {
        x: i32,
        y: i32,
    },
    MenuTagNotFound {
        session_id: u64,
        tag: i32,
    },
    MenuItemDisabled {
        tag: i32,
    },
    MenuItemNotInvocable {
        tag: i32,
    },
    InvalidQuickControlSlot {
        slot: usize,
        limit: usize,
    },
    QuickControlSlotOccupied {
        slot: usize,
        existing_param_id: u32,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiCc {
        cc_number: u8,
    },
    MidiCcConflict {
        channel: u8,
        cc_number: u8,
        existing_param_id: u32,
    },
    ActiveSessionConflict {
        instance_id: u64,
        existing_session_id: u64,
    },
    MissingClipboardValue,
    EmptyMenuItems,
}

impl fmt::Display for ContextMenuSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidThread { actual } => {
                write!(
                    f,
                    "上下文菜单接口仅允许在主界面线程调用，当前线程：{actual:?}"
                )
            }
            Self::ReentrancyForbidden { active_session_id } => {
                write!(
                    f,
                    "禁止在菜单回调期间重入创建菜单，活跃会话：{active_session_id}"
                )
            }
            Self::UnknownParam {
                instance_id,
                param_id,
            } => {
                write!(f, "未找到插件实例 {instance_id} 的参数 {param_id}")
            }
            Self::InvalidParamDescriptor { param_id } => {
                write!(f, "参数 {param_id} 的描述信息或归一化取值非法")
            }
            Self::ParamHiddenOrUnavailable { param_id } => {
                write!(f, "参数 {param_id} 已隐藏，不允许弹出宿主上下文菜单")
            }
            Self::ParamNotAutomatable { param_id } => {
                write!(f, "参数 {param_id} 未声明支持宿主自动化挂载")
            }
            Self::ParamReadOnly { param_id } => {
                write!(f, "参数 {param_id} 为只读参数，拒绝执行写入或重置绑定")
            }
            Self::SessionNotFound { session_id } => {
                write!(f, "未找到上下文菜单会话 {session_id}")
            }
            Self::InvalidSessionState {
                session_id,
                state,
                required,
            } => {
                write!(
                    f,
                    "菜单会话 {session_id} 状态非法，当前为 {state:?}，要求为 {required:?}"
                )
            }
            Self::MenuItemLimitExceeded { count, limit } => {
                write!(f, "菜单项数量 {count} 超出上限 {limit}")
            }
            Self::DuplicateMenuTag { tag } => {
                write!(f, "菜单项标签 {tag} 重复")
            }
            Self::InvalidMenuTagRange { tag, action } => {
                write!(f, "动作 {action:?} 的菜单标签 {tag} 超出宿主保留区间")
            }
            Self::InvalidItemTitle { tag } => {
                write!(f, "菜单项 {tag} 的标题为空或超出长度限制")
            }
            Self::InvalidFlagCombination { tag } => {
                write!(f, "菜单项 {tag} 的标志位组合互相冲突")
            }
            Self::GroupNestingExceeded { depth, limit } => {
                write!(f, "菜单分组嵌套深度 {depth} 超出上限 {limit}")
            }
            Self::UnbalancedMenuGroup => {
                write!(f, "菜单分组起止标志不匹配")
            }
            Self::InvalidAnchorCoordinate { x, y } => {
                write!(f, "菜单弹出锚点坐标 ({x}, {y}) 超出合法屏幕范围")
            }
            Self::MenuTagNotFound { session_id, tag } => {
                write!(f, "菜单会话 {session_id} 中不存在标签 {tag}")
            }
            Self::MenuItemDisabled { tag } => {
                write!(f, "菜单项 {tag} 处于禁用状态，无法执行")
            }
            Self::MenuItemNotInvocable { tag } => {
                write!(f, "菜单项 {tag} 为分隔符或分组节点，不可直接执行")
            }
            Self::InvalidQuickControlSlot { slot, limit } => {
                write!(f, "快捷控制槽位索引 {slot} 越界，合法范围为 0..{limit}")
            }
            Self::QuickControlSlotOccupied {
                slot,
                existing_param_id,
            } => {
                write!(f, "快捷控制槽位 {slot} 已被参数 {existing_param_id} 占用")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "控制器通道 {channel} 非法，合法范围为 0..=15")
            }
            Self::InvalidMidiCc { cc_number } => {
                write!(f, "控制器编号 {cc_number} 非法，合法范围为 0..=127")
            }
            Self::MidiCcConflict {
                channel,
                cc_number,
                existing_param_id,
            } => {
                write!(
                    f,
                    "通道 {channel} 编号 {cc_number} 已绑定参数 {existing_param_id}，发生冲突"
                )
            }
            Self::ActiveSessionConflict {
                instance_id,
                existing_session_id,
            } => {
                write!(
                    f,
                    "插件实例 {instance_id} 已存在活跃菜单会话 {existing_session_id}"
                )
            }
            Self::MissingClipboardValue => {
                write!(f, "参数剪贴板当前无有效值")
            }
            Self::EmptyMenuItems => {
                write!(f, "菜单项列表为空，无法弹出上下文菜单")
            }
        }
    }
}

impl std::error::Error for ContextMenuSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostContextMenuConfig {
    pub allow_supersede_active_menu: bool,
    pub midi_conflict_policy: ConflictPolicy,
    pub quick_control_conflict_policy: ConflictPolicy,
    pub allow_bypass_automation: bool,
    pub default_write_mode: AutomationWriteMode,
}

impl Default for HostContextMenuConfig {
    fn default() -> Self {
        Self {
            allow_supersede_active_menu: true,
            midi_conflict_policy: ConflictPolicy::RejectConflict,
            quick_control_conflict_policy: ConflictPolicy::ReplaceExisting,
            allow_bypass_automation: false,
            default_write_mode: AutomationWriteMode::Read,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub session_id: u64,
    pub key: ParamKey,
    pub action: HostActionKind,
    pub tag: i32,
}

pub struct ComponentHandler3Spec {
    config: HostContextMenuConfig,
    next_session_id: u64,
    next_lane_index: u32,
    next_audit_seq: u64,
    in_callback: bool,
    params: BTreeMap<ParamKey, ParamDescriptor>,
    sessions: BTreeMap<u64, MenuSession>,
    active_by_instance: BTreeMap<u64, u64>,
    automation_lanes: BTreeMap<ParamKey, AutomationMountRecord>,
    midi_by_param: BTreeMap<ParamKey, MidiBinding>,
    midi_by_cc: BTreeMap<(u8, u8), ParamKey>,
    pending_midi_learn: Option<ParamKey>,
    quick_controls: BTreeMap<usize, ParamKey>,
    clipboard_value: Option<f64>,
    audit_log: Vec<AuditEntry>,
}

impl ComponentHandler3Spec {
    pub fn new(config: HostContextMenuConfig) -> Self {
        Self {
            config,
            next_session_id: 1,
            next_lane_index: 1,
            next_audit_seq: 1,
            in_callback: false,
            params: BTreeMap::new(),
            sessions: BTreeMap::new(),
            active_by_instance: BTreeMap::new(),
            automation_lanes: BTreeMap::new(),
            midi_by_param: BTreeMap::new(),
            midi_by_cc: BTreeMap::new(),
            pending_midi_learn: None,
            quick_controls: BTreeMap::new(),
            clipboard_value: None,
            audit_log: Vec::new(),
        }
    }

    pub fn register_param(
        &mut self,
        instance_id: u64,
        descriptor: ParamDescriptor,
    ) -> Result<(), ContextMenuSpecError> {
        if !descriptor.is_valid() {
            return Err(ContextMenuSpecError::InvalidParamDescriptor {
                param_id: descriptor.param_id,
            });
        }
        let key = ParamKey {
            instance_id,
            param_id: descriptor.param_id,
        };
        self.params.insert(key, descriptor);
        Ok(())
    }

    pub fn create_context_menu(
        &mut self,
        thread: ThreadKind,
        track_id: u64,
        instance_id: u64,
        param_id: u32,
    ) -> Result<u64, ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        if self.in_callback {
            let active_session_id = self
                .active_by_instance
                .get(&instance_id)
                .copied()
                .unwrap_or(0);
            return Err(ContextMenuSpecError::ReentrancyForbidden { active_session_id });
        }

        let key = ParamKey {
            instance_id,
            param_id,
        };
        let desc = self
            .params
            .get(&key)
            .ok_or(ContextMenuSpecError::UnknownParam {
                instance_id,
                param_id,
            })?;
        if desc.is_hidden {
            return Err(ContextMenuSpecError::ParamHiddenOrUnavailable { param_id });
        }

        if let Some(&existing_session_id) = self.active_by_instance.get(&instance_id) {
            if self.config.allow_supersede_active_menu {
                if let Some(existing) = self.sessions.get_mut(&existing_session_id) {
                    existing.state = MenuSessionState::Released;
                }
                self.active_by_instance.remove(&instance_id);
            } else {
                return Err(ContextMenuSpecError::ActiveSessionConflict {
                    instance_id,
                    existing_session_id,
                });
            }
        }

        let session_id = self.next_session_id;
        self.next_session_id += 1;

        let session = MenuSession {
            session_id,
            track_id,
            instance_id,
            param_id,
            state: MenuSessionState::Created,
            anchor: None,
            items: Vec::new(),
            invoked_tag: None,
        };
        self.sessions.insert(session_id, session);
        self.active_by_instance.insert(instance_id, session_id);
        Ok(session_id)
    }

    pub fn build_default_host_items(
        &self,
        instance_id: u64,
        param_id: u32,
        quick_control_slot: usize,
    ) -> Result<Vec<MenuItemSpec>, ContextMenuSpecError> {
        if quick_control_slot >= MAX_QUICK_CONTROL_SLOTS {
            return Err(ContextMenuSpecError::InvalidQuickControlSlot {
                slot: quick_control_slot,
                limit: MAX_QUICK_CONTROL_SLOTS,
            });
        }
        let key = ParamKey {
            instance_id,
            param_id,
        };
        let desc = self
            .params
            .get(&key)
            .ok_or(ContextMenuSpecError::UnknownParam {
                instance_id,
                param_id,
            })?;

        let automatable_allowed =
            desc.is_automatable && (!desc.is_bypass || self.config.allow_bypass_automation);
        let has_lane = self.automation_lanes.contains_key(&key);
        let has_midi = self.midi_by_param.contains_key(&key);
        let lane_locked = self
            .automation_lanes
            .get(&key)
            .map(|record| record.locked)
            .unwrap_or(false);
        let slot_bound = self.quick_controls.get(&quick_control_slot) == Some(&key);

        let items = vec![
            MenuItemSpec {
                tag: 1001,
                title: String::from("快捷挂载自动化轨道"),
                action: HostActionKind::QuickMountAutomation,
                flags: MenuItemFlags {
                    is_disabled: !automatable_allowed || desc.is_read_only,
                    is_checked: has_lane,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: None,
                target_lane_mode: Some(self.config.default_write_mode),
            },
            MenuItemSpec {
                tag: 1002,
                title: String::from("显示自动化轨道"),
                action: HostActionKind::ShowAutomationLane,
                flags: MenuItemFlags {
                    is_disabled: !has_lane,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: None,
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1003,
                title: String::from("锁定自动化写入"),
                action: HostActionKind::ToggleAutomationLock,
                flags: MenuItemFlags {
                    is_disabled: !has_lane,
                    is_checked: lane_locked,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: None,
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1010,
                title: String::from("分隔线"),
                action: HostActionKind::CustomPluginItem,
                flags: MenuItemFlags::separator(),
                quick_control_slot: None,
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1004,
                title: String::from("开始控制器学习绑定"),
                action: HostActionKind::StartMidiLearn,
                flags: MenuItemFlags {
                    is_disabled: desc.is_read_only,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: None,
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1005,
                title: String::from("解除控制器绑定"),
                action: HostActionKind::ClearMidiBinding,
                flags: MenuItemFlags {
                    is_disabled: !has_midi,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: None,
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1006,
                title: String::from("分配至快捷控制槽"),
                action: HostActionKind::AssignQuickControl,
                flags: MenuItemFlags {
                    is_disabled: desc.is_read_only,
                    is_checked: slot_bound,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: Some(quick_control_slot),
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1007,
                title: String::from("移除快捷控制槽绑定"),
                action: HostActionKind::RemoveQuickControl,
                flags: MenuItemFlags {
                    is_disabled: !slot_bound,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: Some(quick_control_slot),
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1008,
                title: String::from("复制参数当前值"),
                action: HostActionKind::CopyParamValue,
                flags: MenuItemFlags::none(),
                quick_control_slot: None,
                target_lane_mode: None,
            },
            MenuItemSpec {
                tag: 1009,
                title: String::from("重置为默认值"),
                action: HostActionKind::ResetToDefault,
                flags: MenuItemFlags {
                    is_disabled: desc.is_read_only,
                    ..MenuItemFlags::none()
                },
                quick_control_slot: None,
                target_lane_mode: None,
            },
        ];
        Ok(items)
    }

    pub fn populate_menu(
        &mut self,
        thread: ThreadKind,
        session_id: u64,
        items: Vec<MenuItemSpec>,
    ) -> Result<(), ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(ContextMenuSpecError::SessionNotFound { session_id })?;
        if session.state != MenuSessionState::Created {
            return Err(ContextMenuSpecError::InvalidSessionState {
                session_id,
                state: session.state,
                required: MenuSessionState::Created,
            });
        }
        validate_menu_items(&items)?;
        session.items = items;
        session.state = MenuSessionState::Populated;
        Ok(())
    }

    pub fn popup_menu(
        &mut self,
        thread: ThreadKind,
        session_id: u64,
        anchor: MenuAnchor,
    ) -> Result<(), ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        if !(MIN_COORD..=MAX_COORD).contains(&anchor.x)
            || !(MIN_COORD..=MAX_COORD).contains(&anchor.y)
        {
            return Err(ContextMenuSpecError::InvalidAnchorCoordinate {
                x: anchor.x,
                y: anchor.y,
            });
        }
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(ContextMenuSpecError::SessionNotFound { session_id })?;
        if session.state != MenuSessionState::Populated {
            return Err(ContextMenuSpecError::InvalidSessionState {
                session_id,
                state: session.state,
                required: MenuSessionState::Populated,
            });
        }
        if session.items.is_empty() {
            return Err(ContextMenuSpecError::EmptyMenuItems);
        }
        session.anchor = Some(anchor);
        session.state = MenuSessionState::Presented;
        Ok(())
    }

    pub fn execute_menu_item(
        &mut self,
        thread: ThreadKind,
        session_id: u64,
        tag: i32,
    ) -> Result<HostActionEffect, ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        let (track_id, instance_id, param_id, item) = {
            let session = self
                .sessions
                .get(&session_id)
                .ok_or(ContextMenuSpecError::SessionNotFound { session_id })?;
            if session.state != MenuSessionState::Presented {
                return Err(ContextMenuSpecError::InvalidSessionState {
                    session_id,
                    state: session.state,
                    required: MenuSessionState::Presented,
                });
            }
            let found = session
                .items
                .iter()
                .find(|entry| entry.tag == tag)
                .cloned()
                .ok_or(ContextMenuSpecError::MenuTagNotFound { session_id, tag })?;
            if found.flags.is_separator || found.flags.is_group_start || found.flags.is_group_end {
                return Err(ContextMenuSpecError::MenuItemNotInvocable { tag });
            }
            if found.flags.is_disabled {
                return Err(ContextMenuSpecError::MenuItemDisabled { tag });
            }
            (
                session.track_id,
                session.instance_id,
                session.param_id,
                found,
            )
        };

        let key = ParamKey {
            instance_id,
            param_id,
        };
        self.in_callback = true;
        let result = self.apply_action(track_id, key, &item);
        self.in_callback = false;

        let effect = result?;
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.state = MenuSessionState::Invoked;
            session.invoked_tag = Some(tag);
        }
        self.audit_log.push(AuditEntry {
            sequence: self.next_audit_seq,
            session_id,
            key,
            action: item.action,
            tag,
        });
        self.next_audit_seq += 1;
        Ok(effect)
    }

    pub fn dismiss_menu(
        &mut self,
        thread: ThreadKind,
        session_id: u64,
    ) -> Result<(), ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(ContextMenuSpecError::SessionNotFound { session_id })?;
        if session.state != MenuSessionState::Presented {
            return Err(ContextMenuSpecError::InvalidSessionState {
                session_id,
                state: session.state,
                required: MenuSessionState::Presented,
            });
        }
        session.state = MenuSessionState::Dismissed;
        Ok(())
    }

    pub fn release_menu(
        &mut self,
        thread: ThreadKind,
        session_id: u64,
    ) -> Result<(), ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        let instance_id = {
            let session = self
                .sessions
                .get_mut(&session_id)
                .ok_or(ContextMenuSpecError::SessionNotFound { session_id })?;
            if session.state == MenuSessionState::Released {
                return Err(ContextMenuSpecError::InvalidSessionState {
                    session_id,
                    state: session.state,
                    required: MenuSessionState::Dismissed,
                });
            }
            session.state = MenuSessionState::Released;
            session.instance_id
        };
        if self.active_by_instance.get(&instance_id) == Some(&session_id) {
            self.active_by_instance.remove(&instance_id);
        }
        Ok(())
    }

    pub fn complete_midi_learn(
        &mut self,
        thread: ThreadKind,
        channel: u8,
        cc_number: u8,
    ) -> Result<MidiBinding, ContextMenuSpecError> {
        ensure_ui_thread(thread)?;
        if channel > 15 {
            return Err(ContextMenuSpecError::InvalidMidiChannel { channel });
        }
        if cc_number > 127 {
            return Err(ContextMenuSpecError::InvalidMidiCc { cc_number });
        }
        let target_key = self
            .pending_midi_learn
            .ok_or(ContextMenuSpecError::UnknownParam {
                instance_id: 0,
                param_id: 0,
            })?;
        if let Some(&existing_key) = self.midi_by_cc.get(&(channel, cc_number)) {
            if existing_key != target_key {
                if self.config.midi_conflict_policy == ConflictPolicy::RejectConflict {
                    return Err(ContextMenuSpecError::MidiCcConflict {
                        channel,
                        cc_number,
                        existing_param_id: existing_key.param_id,
                    });
                }
                self.midi_by_param.remove(&existing_key);
            }
        }
        if let Some(prev) = self.midi_by_param.remove(&target_key) {
            self.midi_by_cc.remove(&(prev.channel, prev.cc_number));
        }
        let binding = MidiBinding {
            channel,
            cc_number,
            instance_id: target_key.instance_id,
            param_id: target_key.param_id,
        };
        self.midi_by_cc.insert((channel, cc_number), target_key);
        self.midi_by_param.insert(target_key, binding.clone());
        self.pending_midi_learn = None;
        Ok(binding)
    }

    pub fn automation_record(&self, key: ParamKey) -> Option<&AutomationMountRecord> {
        self.automation_lanes.get(&key)
    }

    pub fn midi_binding(&self, key: ParamKey) -> Option<&MidiBinding> {
        self.midi_by_param.get(&key)
    }

    pub fn quick_control_entry(&self, slot: usize) -> Option<QuickControlEntry> {
        self.quick_controls
            .get(&slot)
            .copied()
            .map(|key| QuickControlEntry { slot, key })
    }

    pub fn clipboard_value(&self) -> Option<f64> {
        self.clipboard_value
    }

    pub fn pending_midi_learn_target(&self) -> Option<ParamKey> {
        self.pending_midi_learn
    }

    pub fn session(&self, session_id: u64) -> Option<&MenuSession> {
        self.sessions.get(&session_id)
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn param_current_value(&self, key: ParamKey) -> Option<f64> {
        self.params.get(&key).map(|desc| desc.current_normalized)
    }

    fn apply_action(
        &mut self,
        track_id: u64,
        key: ParamKey,
        item: &MenuItemSpec,
    ) -> Result<HostActionEffect, ContextMenuSpecError> {
        let desc = self
            .params
            .get(&key)
            .cloned()
            .ok_or(ContextMenuSpecError::UnknownParam {
                instance_id: key.instance_id,
                param_id: key.param_id,
            })?;

        match item.action {
            HostActionKind::QuickMountAutomation => {
                if !desc.is_automatable || (desc.is_bypass && !self.config.allow_bypass_automation)
                {
                    return Err(ContextMenuSpecError::ParamNotAutomatable {
                        param_id: key.param_id,
                    });
                }
                if desc.is_read_only {
                    return Err(ContextMenuSpecError::ParamReadOnly {
                        param_id: key.param_id,
                    });
                }
                let mode = item
                    .target_lane_mode
                    .unwrap_or(self.config.default_write_mode);
                if let Some(existing) = self.automation_lanes.get_mut(&key) {
                    existing.mode = mode;
                    return Ok(HostActionEffect::AutomationQuickMounted {
                        record: existing.clone(),
                        created_new: false,
                    });
                }
                let lane_index = self.next_lane_index;
                self.next_lane_index += 1;
                let record = AutomationMountRecord {
                    track_id,
                    key,
                    lane_index,
                    mode,
                    locked: false,
                    armed: true,
                    baseline_normalized: desc.current_normalized,
                };
                self.automation_lanes.insert(key, record.clone());
                Ok(HostActionEffect::AutomationQuickMounted {
                    record,
                    created_new: true,
                })
            }
            HostActionKind::ShowAutomationLane => {
                let record = self.automation_lanes.get(&key).ok_or(
                    ContextMenuSpecError::ParamNotAutomatable {
                        param_id: key.param_id,
                    },
                )?;
                Ok(HostActionEffect::AutomationLaneShown {
                    track_id: record.track_id,
                    key,
                    lane_index: record.lane_index,
                })
            }
            HostActionKind::ToggleAutomationLock => {
                let record = self.automation_lanes.get_mut(&key).ok_or(
                    ContextMenuSpecError::ParamNotAutomatable {
                        param_id: key.param_id,
                    },
                )?;
                record.locked = !record.locked;
                Ok(HostActionEffect::AutomationLockToggled {
                    key,
                    locked: record.locked,
                })
            }
            HostActionKind::StartMidiLearn => {
                if desc.is_read_only {
                    return Err(ContextMenuSpecError::ParamReadOnly {
                        param_id: key.param_id,
                    });
                }
                self.pending_midi_learn = Some(key);
                Ok(HostActionEffect::MidiLearnStarted { key })
            }
            HostActionKind::ClearMidiBinding => {
                let removed = if let Some(prev) = self.midi_by_param.remove(&key) {
                    self.midi_by_cc.remove(&(prev.channel, prev.cc_number));
                    true
                } else {
                    false
                };
                Ok(HostActionEffect::MidiBindingCleared { key, removed })
            }
            HostActionKind::AssignQuickControl => {
                if desc.is_read_only {
                    return Err(ContextMenuSpecError::ParamReadOnly {
                        param_id: key.param_id,
                    });
                }
                let slot = item.quick_control_slot.unwrap_or(0);
                if slot >= MAX_QUICK_CONTROL_SLOTS {
                    return Err(ContextMenuSpecError::InvalidQuickControlSlot {
                        slot,
                        limit: MAX_QUICK_CONTROL_SLOTS,
                    });
                }
                let replaced_key = if let Some(&existing) = self.quick_controls.get(&slot) {
                    if existing != key
                        && self.config.quick_control_conflict_policy
                            == ConflictPolicy::RejectConflict
                    {
                        return Err(ContextMenuSpecError::QuickControlSlotOccupied {
                            slot,
                            existing_param_id: existing.param_id,
                        });
                    }
                    Some(existing)
                } else {
                    None
                };
                self.quick_controls.insert(slot, key);
                Ok(HostActionEffect::QuickControlAssigned {
                    slot,
                    key,
                    replaced_key,
                })
            }
            HostActionKind::RemoveQuickControl => {
                let slot = item.quick_control_slot.unwrap_or(0);
                if slot >= MAX_QUICK_CONTROL_SLOTS {
                    return Err(ContextMenuSpecError::InvalidQuickControlSlot {
                        slot,
                        limit: MAX_QUICK_CONTROL_SLOTS,
                    });
                }
                if self.quick_controls.get(&slot) == Some(&key) {
                    self.quick_controls.remove(&slot);
                }
                Ok(HostActionEffect::QuickControlRemoved { slot, key })
            }
            HostActionKind::CopyParamValue => {
                self.clipboard_value = Some(desc.current_normalized);
                Ok(HostActionEffect::ParamValueCopied {
                    key,
                    normalized_value: desc.current_normalized,
                })
            }
            HostActionKind::ResetToDefault => {
                if desc.is_read_only {
                    return Err(ContextMenuSpecError::ParamReadOnly {
                        param_id: key.param_id,
                    });
                }
                if let Some(mutable) = self.params.get_mut(&key) {
                    mutable.current_normalized = mutable.default_normalized;
                }
                Ok(HostActionEffect::ParamResetToDefault {
                    key,
                    default_normalized: desc.default_normalized,
                })
            }
            HostActionKind::CustomPluginItem => {
                Ok(HostActionEffect::CustomPluginCallback { tag: item.tag, key })
            }
        }
    }
}

pub fn ensure_ui_thread(thread: ThreadKind) -> Result<(), ContextMenuSpecError> {
    if thread != ThreadKind::UiMain {
        return Err(ContextMenuSpecError::InvalidThread { actual: thread });
    }
    Ok(())
}

pub fn validate_menu_items(items: &[MenuItemSpec]) -> Result<(), ContextMenuSpecError> {
    if items.is_empty() {
        return Err(ContextMenuSpecError::EmptyMenuItems);
    }
    if items.len() > MAX_MENU_ITEMS {
        return Err(ContextMenuSpecError::MenuItemLimitExceeded {
            count: items.len(),
            limit: MAX_MENU_ITEMS,
        });
    }
    let mut seen_tags = BTreeSet::new();
    let mut group_depth = 0usize;

    for item in items {
        if !seen_tags.insert(item.tag) {
            return Err(ContextMenuSpecError::DuplicateMenuTag { tag: item.tag });
        }
        let flag_count = usize::from(item.flags.is_separator)
            + usize::from(item.flags.is_group_start)
            + usize::from(item.flags.is_group_end);
        if flag_count > 1 {
            return Err(ContextMenuSpecError::InvalidFlagCombination { tag: item.tag });
        }
        if item.flags.is_separator && item.flags.is_checked {
            return Err(ContextMenuSpecError::InvalidFlagCombination { tag: item.tag });
        }
        if item.action == HostActionKind::CustomPluginItem {
            let valid_sep =
                item.flags.is_separator && (HOST_TAG_MIN..=HOST_TAG_MAX).contains(&item.tag);
            let valid_plugin = (PLUGIN_TAG_MIN..=PLUGIN_TAG_MAX).contains(&item.tag);
            if !valid_sep && !valid_plugin {
                return Err(ContextMenuSpecError::InvalidMenuTagRange {
                    tag: item.tag,
                    action: item.action,
                });
            }
        } else if !(HOST_TAG_MIN..=HOST_TAG_MAX).contains(&item.tag) {
            return Err(ContextMenuSpecError::InvalidMenuTagRange {
                tag: item.tag,
                action: item.action,
            });
        }
        if !item.flags.is_separator
            && !item.flags.is_group_end
            && (item.title.trim().is_empty() || item.title.chars().count() > MAX_TITLE_CHARS)
        {
            return Err(ContextMenuSpecError::InvalidItemTitle { tag: item.tag });
        }
        if item.flags.is_group_start {
            group_depth += 1;
            if group_depth > MAX_GROUP_DEPTH {
                return Err(ContextMenuSpecError::GroupNestingExceeded {
                    depth: group_depth,
                    limit: MAX_GROUP_DEPTH,
                });
            }
        } else if item.flags.is_group_end {
            if group_depth == 0 {
                return Err(ContextMenuSpecError::UnbalancedMenuGroup);
            }
            group_depth -= 1;
        }
    }

    if group_depth != 0 {
        return Err(ContextMenuSpecError::UnbalancedMenuGroup);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
