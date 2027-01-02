use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_BANK_WIDTH: usize = 8;
const MAX_BANK_WIDTH: usize = 64;
const MAX_SOFTKEY_SLOTS_PER_PAGE: u8 = 48;
const MAX_OVERLAY_DEPTH: usize = 8;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EuconFocusLockMode {
    Unlocked,
    TrackLocked,
    BankLocked,
    DualLocked,
}

impl EuconFocusLockMode {
    pub fn locks_track(self) -> bool {
        matches!(self, Self::TrackLocked | Self::DualLocked)
    }

    pub fn locks_bank(self) -> bool {
        matches!(self, Self::BankLocked | Self::DualLocked)
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Unlocked => 0,
            Self::TrackLocked => 1,
            Self::BankLocked => 2,
            Self::DualLocked => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EuconSurfaceZone {
    MainSoftkeys,
    TrackSoftkeys,
    TouchscreenSoftkeys,
    ChannelStripBank,
}

impl EuconSurfaceZone {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::MainSoftkeys => 0,
            Self::TrackSoftkeys => 1,
            Self::TouchscreenSoftkeys => 2,
            Self::ChannelStripBank => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EuconBankAlignPolicy {
    SnapToBankBoundary,
    MinimalNudge,
}

impl EuconBankAlignPolicy {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::SnapToBankBoundary => 0,
            Self::MinimalNudge => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EuconSyncDisposition {
    Applied,
    SuppressedByTrackLock,
    SuppressedByBankLock,
    NoChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconSyncError {
    InvalidConfig(String),
    EmptyIdentifier(String),
    SlotOutOfRange { slot_index: u8, max_slots: u8 },
    DuplicatePageId(String),
    PageNotFound(String),
    TrackNotFound(u32),
    BankLocked { mode: EuconFocusLockMode },
    TrackLocked { locked_track_id: u32 },
    OverlayDepthExceeded { max_depth: usize },
    OverlayStackEmpty,
    RevisionConflict { expected: u64, actual: u64 },
    InvariantViolation(String),
    ArithmeticOverflow(String),
}

impl fmt::Display for EuconSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{}", msg),
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空：{}", field),
            Self::SlotOutOfRange {
                slot_index,
                max_slots,
            } => write!(
                f,
                "软键槽位越界：当前为 {}，允许范围为 0..{}",
                slot_index, max_slots
            ),
            Self::DuplicatePageId(page_id) => write!(f, "软键页面标识重复：{}", page_id),
            Self::PageNotFound(page_id) => write!(f, "未找到指定软键页面：{}", page_id),
            Self::TrackNotFound(track_id) => write!(f, "未找到指定轨道：{}", track_id),
            Self::BankLocked { mode } => write!(f, "通道库已锁定，无法执行翻页或微调：{:?}", mode),
            Self::TrackLocked { locked_track_id } => {
                write!(f, "轨道焦点已锁定，目标锁定轨道：{}", locked_track_id)
            }
            Self::OverlayDepthExceeded { max_depth } => {
                write!(f, "软键浮层嵌套深度超出上限：{}", max_depth)
            }
            Self::OverlayStackEmpty => write!(f, "软键浮层栈为空，无法弹出"),
            Self::RevisionConflict { expected, actual } => write!(
                f,
                "同步版本号冲突：期望版本 {}，当前实际版本 {}",
                expected, actual
            ),
            Self::InvariantViolation(msg) => write!(f, "同步不变量校验失败：{}", msg),
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出：{}", msg),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSyncConfig {
    pub bank_width: usize,
    pub max_softkey_slots_per_page: u8,
    pub max_overlay_depth: usize,
    pub bank_align_policy: EuconBankAlignPolicy,
    pub follow_focus_when_unlocked: bool,
    pub hide_unavailable_locked_bindings: bool,
}

impl Default for EuconSyncConfig {
    fn default() -> Self {
        Self {
            bank_width: DEFAULT_BANK_WIDTH,
            max_softkey_slots_per_page: 12,
            max_overlay_depth: 4,
            bank_align_policy: EuconBankAlignPolicy::SnapToBankBoundary,
            follow_focus_when_unlocked: true,
            hide_unavailable_locked_bindings: false,
        }
    }
}

impl EuconSyncConfig {
    pub fn validate(&self) -> Result<(), EuconSyncError> {
        if self.bank_width == 0 || self.bank_width > MAX_BANK_WIDTH {
            return Err(EuconSyncError::InvalidConfig(format!(
                "通道库宽度必须位于 1..={}，当前为 {}",
                MAX_BANK_WIDTH, self.bank_width
            )));
        }
        if self.max_softkey_slots_per_page == 0
            || self.max_softkey_slots_per_page > MAX_SOFTKEY_SLOTS_PER_PAGE
        {
            return Err(EuconSyncError::InvalidConfig(format!(
                "单页软键槽位数必须位于 1..={}，当前为 {}",
                MAX_SOFTKEY_SLOTS_PER_PAGE, self.max_softkey_slots_per_page
            )));
        }
        if self.max_overlay_depth == 0 || self.max_overlay_depth > MAX_OVERLAY_DEPTH {
            return Err(EuconSyncError::InvalidConfig(format!(
                "软键浮层最大深度必须位于 1..={}，当前为 {}",
                MAX_OVERLAY_DEPTH, self.max_overlay_depth
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSoftkeyBinding {
    pub slot_index: u8,
    pub command_id: String,
    pub label: String,
    pub zone: EuconSurfaceZone,
    pub color_index: u8,
    pub latched: bool,
    pub requires_focus_lock: bool,
}

impl EuconSoftkeyBinding {
    pub fn new(
        slot_index: u8,
        command_id: String,
        label: String,
        zone: EuconSurfaceZone,
        color_index: u8,
        latched: bool,
        requires_focus_lock: bool,
    ) -> Result<Self, EuconSyncError> {
        if command_id.trim().is_empty() {
            return Err(EuconSyncError::EmptyIdentifier("软键命令标识".to_string()));
        }
        if label.trim().is_empty() {
            return Err(EuconSyncError::EmptyIdentifier("软键显示标签".to_string()));
        }
        Ok(Self {
            slot_index,
            command_id,
            label,
            zone,
            color_index,
            latched,
            requires_focus_lock,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSoftkeyPage {
    pub page_id: String,
    pub title: String,
    pub order_index: u16,
    pub bank_context_sensitive: bool,
    pub bindings: BTreeMap<u8, EuconSoftkeyBinding>,
}

impl EuconSoftkeyPage {
    pub fn new(
        page_id: String,
        title: String,
        order_index: u16,
        bank_context_sensitive: bool,
    ) -> Result<Self, EuconSyncError> {
        if page_id.trim().is_empty() {
            return Err(EuconSyncError::EmptyIdentifier("软键页面标识".to_string()));
        }
        if title.trim().is_empty() {
            return Err(EuconSyncError::EmptyIdentifier("软键页面标题".to_string()));
        }
        Ok(Self {
            page_id,
            title,
            order_index,
            bank_context_sensitive,
            bindings: BTreeMap::new(),
        })
    }

    pub fn insert_binding(
        &mut self,
        binding: EuconSoftkeyBinding,
        max_slots: u8,
    ) -> Result<(), EuconSyncError> {
        if binding.slot_index >= max_slots {
            return Err(EuconSyncError::SlotOutOfRange {
                slot_index: binding.slot_index,
                max_slots,
            });
        }
        self.bindings.insert(binding.slot_index, binding);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconChannelEntry {
    pub track_id: u32,
    pub order_index: u32,
    pub name: String,
    pub visible: bool,
    pub folder_member: bool,
    pub muted: bool,
    pub soloed: bool,
}

impl EuconChannelEntry {
    pub fn new(
        track_id: u32,
        order_index: u32,
        name: String,
        visible: bool,
        folder_member: bool,
        muted: bool,
        soloed: bool,
    ) -> Result<Self, EuconSyncError> {
        if name.trim().is_empty() {
            return Err(EuconSyncError::EmptyIdentifier("通道名称".to_string()));
        }
        Ok(Self {
            track_id,
            order_index,
            name,
            visible,
            folder_member,
            muted,
            soloed,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconResolvedSoftkey {
    pub slot_index: u8,
    pub command_id: String,
    pub label: String,
    pub zone: EuconSurfaceZone,
    pub color_index: u8,
    pub latched: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconBankWindow {
    pub bank_offset: usize,
    pub bank_width: usize,
    pub total_visible_channels: usize,
    pub visible_track_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSyncSnapshot {
    pub revision: u64,
    pub active_page_id: String,
    pub effective_page_id: String,
    pub overlay_depth: usize,
    pub resolved_softkeys: Vec<EuconResolvedSoftkey>,
    pub bank_window: EuconBankWindow,
    pub focus_lock_mode: EuconFocusLockMode,
    pub focused_track_id: Option<u32>,
    pub locked_track_id: Option<u32>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconSyncEvent {
    PageSwitched {
        from_page_id: String,
        to_page_id: String,
        revision: u64,
    },
    OverlayPushed {
        page_id: String,
        depth: usize,
        revision: u64,
    },
    OverlayPopped {
        page_id: String,
        depth: usize,
        revision: u64,
    },
    BankWindowMoved {
        from_offset: usize,
        to_offset: usize,
        revision: u64,
    },
    FocusChanged {
        track_id: Option<u32>,
        disposition: EuconSyncDisposition,
        revision: u64,
    },
    FocusLockChanged {
        mode: EuconFocusLockMode,
        locked_track_id: Option<u32>,
        revision: u64,
    },
    LockedTrackRemoved {
        removed_track_id: u32,
        revision: u64,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EuconSyncMetrics {
    pub page_switches: u64,
    pub overlay_pushes: u64,
    pub overlay_pops: u64,
    pub bank_moves: u64,
    pub focus_updates_applied: u64,
    pub focus_updates_suppressed: u64,
    pub remote_conflicts: u64,
}

#[derive(Debug, Clone)]
pub struct EuconSyncCoordinator {
    config: EuconSyncConfig,
    pages: BTreeMap<String, EuconSoftkeyPage>,
    page_order: Vec<String>,
    active_page_id: String,
    overlay_stack: Vec<String>,
    channels: BTreeMap<u32, EuconChannelEntry>,
    bank_offset: usize,
    focus_lock_mode: EuconFocusLockMode,
    focused_track_id: Option<u32>,
    locked_track_id: Option<u32>,
    revision: u64,
    events: Vec<EuconSyncEvent>,
    metrics: EuconSyncMetrics,
}

impl EuconSyncCoordinator {
    pub fn new(
        config: EuconSyncConfig,
        initial_page: EuconSoftkeyPage,
    ) -> Result<Self, EuconSyncError> {
        config.validate()?;
        for slot_index in initial_page.bindings.keys() {
            if *slot_index >= config.max_softkey_slots_per_page {
                return Err(EuconSyncError::SlotOutOfRange {
                    slot_index: *slot_index,
                    max_slots: config.max_softkey_slots_per_page,
                });
            }
        }
        let active_page_id = initial_page.page_id.clone();
        let mut pages = BTreeMap::new();
        pages.insert(active_page_id.clone(), initial_page);
        let page_order = vec![active_page_id.clone()];
        Ok(Self {
            config,
            pages,
            page_order,
            active_page_id,
            overlay_stack: Vec::new(),
            channels: BTreeMap::new(),
            bank_offset: 0,
            focus_lock_mode: EuconFocusLockMode::Unlocked,
            focused_track_id: None,
            locked_track_id: None,
            revision: 1,
            events: Vec::new(),
            metrics: EuconSyncMetrics::default(),
        })
    }

    pub fn config(&self) -> &EuconSyncConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn metrics(&self) -> &EuconSyncMetrics {
        &self.metrics
    }

    pub fn events(&self) -> &[EuconSyncEvent] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    pub fn focus_lock_mode(&self) -> EuconFocusLockMode {
        self.focus_lock_mode
    }

    pub fn focused_track_id(&self) -> Option<u32> {
        self.focused_track_id
    }

    pub fn locked_track_id(&self) -> Option<u32> {
        self.locked_track_id
    }

    pub fn active_page_id(&self) -> &str {
        &self.active_page_id
    }

    pub fn effective_page_id(&self) -> &str {
        self.overlay_stack
            .last()
            .map(String::as_str)
            .unwrap_or(self.active_page_id.as_str())
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn register_page(&mut self, page: EuconSoftkeyPage) -> Result<(), EuconSyncError> {
        if self.pages.contains_key(&page.page_id) {
            return Err(EuconSyncError::DuplicatePageId(page.page_id));
        }
        for slot_index in page.bindings.keys() {
            if *slot_index >= self.config.max_softkey_slots_per_page {
                return Err(EuconSyncError::SlotOutOfRange {
                    slot_index: *slot_index,
                    max_slots: self.config.max_softkey_slots_per_page,
                });
            }
        }
        let page_id = page.page_id.clone();
        self.pages.insert(page_id, page);
        self.rebuild_page_order();
        self.bump_revision()?;
        Ok(())
    }

    fn rebuild_page_order(&mut self) {
        let mut ordered: Vec<(u16, String)> = self
            .pages
            .values()
            .map(|p| (p.order_index, p.page_id.clone()))
            .collect();
        ordered.sort();
        self.page_order = ordered.into_iter().map(|(_, id)| id).collect();
    }

    fn bump_revision(&mut self) -> Result<u64, EuconSyncError> {
        let next = self
            .revision
            .checked_add(1)
            .ok_or_else(|| EuconSyncError::ArithmeticOverflow("同步版本号已达上限".to_string()))?;
        self.revision = next;
        Ok(next)
    }

    pub fn switch_page(&mut self, page_id: &str) -> Result<EuconSyncDisposition, EuconSyncError> {
        if !self.pages.contains_key(page_id) {
            return Err(EuconSyncError::PageNotFound(page_id.to_string()));
        }
        if self.active_page_id == page_id {
            return Ok(EuconSyncDisposition::NoChange);
        }
        let from_page_id = self.active_page_id.clone();
        self.active_page_id = page_id.to_string();
        let revision = self.bump_revision()?;
        self.metrics.page_switches = self.metrics.page_switches.saturating_add(1);
        self.events.push(EuconSyncEvent::PageSwitched {
            from_page_id,
            to_page_id: page_id.to_string(),
            revision,
        });
        Ok(EuconSyncDisposition::Applied)
    }

    pub fn step_page(&mut self, delta: i32) -> Result<String, EuconSyncError> {
        let len = self.page_order.len();
        if len == 0 {
            return Err(EuconSyncError::InvariantViolation(
                "软键页面列表为空".to_string(),
            ));
        }
        let current_idx = self
            .page_order
            .iter()
            .position(|id| id == &self.active_page_id)
            .ok_or_else(|| EuconSyncError::PageNotFound(self.active_page_id.clone()))?;
        let len_i64 = i64::try_from(len)
            .map_err(|_| EuconSyncError::ArithmeticOverflow("页面数量超出整数范围".to_string()))?;
        let cur_i64 = i64::try_from(current_idx)
            .map_err(|_| EuconSyncError::ArithmeticOverflow("页面索引超出整数范围".to_string()))?;
        let raw = cur_i64
            .checked_add(i64::from(delta))
            .ok_or_else(|| EuconSyncError::ArithmeticOverflow("页面步进计算溢出".to_string()))?;
        let wrapped = raw.rem_euclid(len_i64);
        let next_idx = usize::try_from(wrapped)
            .map_err(|_| EuconSyncError::ArithmeticOverflow("目标页面索引无效".to_string()))?;
        let next_id =
            self.page_order.get(next_idx).cloned().ok_or_else(|| {
                EuconSyncError::InvariantViolation("目标软键页面越界".to_string())
            })?;
        self.switch_page(&next_id)?;
        Ok(next_id)
    }

    pub fn push_overlay_page(&mut self, page_id: &str) -> Result<(), EuconSyncError> {
        if !self.pages.contains_key(page_id) {
            return Err(EuconSyncError::PageNotFound(page_id.to_string()));
        }
        if self.overlay_stack.len() >= self.config.max_overlay_depth {
            return Err(EuconSyncError::OverlayDepthExceeded {
                max_depth: self.config.max_overlay_depth,
            });
        }
        self.overlay_stack.push(page_id.to_string());
        let depth = self.overlay_stack.len();
        let revision = self.bump_revision()?;
        self.metrics.overlay_pushes = self.metrics.overlay_pushes.saturating_add(1);
        self.events.push(EuconSyncEvent::OverlayPushed {
            page_id: page_id.to_string(),
            depth,
            revision,
        });
        Ok(())
    }

    pub fn pop_overlay_page(&mut self) -> Result<String, EuconSyncError> {
        let popped = self
            .overlay_stack
            .pop()
            .ok_or(EuconSyncError::OverlayStackEmpty)?;
        let depth = self.overlay_stack.len();
        let revision = self.bump_revision()?;
        self.metrics.overlay_pops = self.metrics.overlay_pops.saturating_add(1);
        self.events.push(EuconSyncEvent::OverlayPopped {
            page_id: popped.clone(),
            depth,
            revision,
        });
        Ok(popped)
    }

    pub fn visible_track_ids_ordered(&self) -> Vec<u32> {
        let mut entries: Vec<(u32, u32)> = self
            .channels
            .values()
            .filter(|c| c.visible)
            .map(|c| (c.order_index, c.track_id))
            .collect();
        entries.sort();
        entries.into_iter().map(|(_, track_id)| track_id).collect()
    }

    fn max_bank_offset(&self, visible_len: usize) -> usize {
        visible_len.saturating_sub(self.config.bank_width)
    }

    pub fn reconcile_channels(
        &mut self,
        new_channels: BTreeMap<u32, EuconChannelEntry>,
    ) -> Result<(), EuconSyncError> {
        self.channels = new_channels;
        let visible = self.visible_track_ids_ordered();
        let max_offset = self.max_bank_offset(visible.len());
        let mut mutated = false;

        if self.bank_offset > max_offset {
            let from_offset = self.bank_offset;
            self.bank_offset = max_offset;
            let revision = self.bump_revision()?;
            mutated = true;
            self.metrics.bank_moves = self.metrics.bank_moves.saturating_add(1);
            self.events.push(EuconSyncEvent::BankWindowMoved {
                from_offset,
                to_offset: max_offset,
                revision,
            });
        }

        if let Some(focused) = self.focused_track_id
            && !self.channels.contains_key(&focused)
        {
            self.focused_track_id = None;
            mutated = true;
        }

        if let Some(locked) = self.locked_track_id
            && !self.channels.contains_key(&locked)
        {
            self.locked_track_id = None;
            self.focus_lock_mode = match self.focus_lock_mode {
                EuconFocusLockMode::TrackLocked => EuconFocusLockMode::Unlocked,
                EuconFocusLockMode::DualLocked => EuconFocusLockMode::BankLocked,
                other => other,
            };
            let revision = self.bump_revision()?;
            mutated = true;
            self.events.push(EuconSyncEvent::LockedTrackRemoved {
                removed_track_id: locked,
                revision,
            });
            self.events.push(EuconSyncEvent::FocusLockChanged {
                mode: self.focus_lock_mode,
                locked_track_id: None,
                revision,
            });
        }

        if !mutated {
            self.bump_revision()?;
        }
        Ok(())
    }

    pub fn set_focus_lock_mode(
        &mut self,
        mode: EuconFocusLockMode,
        explicit_track_id: Option<u32>,
    ) -> Result<(), EuconSyncError> {
        let next_locked_track = if mode.locks_track() {
            let target = explicit_track_id
                .or(self.locked_track_id)
                .or(self.focused_track_id)
                .ok_or_else(|| {
                    EuconSyncError::InvalidConfig("锁定轨道焦点时必须存在目标轨道".to_string())
                })?;
            if !self.channels.contains_key(&target) {
                return Err(EuconSyncError::TrackNotFound(target));
            }
            Some(target)
        } else {
            None
        };

        self.focus_lock_mode = mode;
        self.locked_track_id = next_locked_track;
        if let Some(tid) = next_locked_track {
            self.focused_track_id = Some(tid);
        }
        let revision = self.bump_revision()?;
        self.events.push(EuconSyncEvent::FocusLockChanged {
            mode,
            locked_track_id: next_locked_track,
            revision,
        });
        Ok(())
    }

    pub fn apply_daw_focus(
        &mut self,
        track_id: u32,
    ) -> Result<EuconSyncDisposition, EuconSyncError> {
        if !self.channels.contains_key(&track_id) {
            return Err(EuconSyncError::TrackNotFound(track_id));
        }

        if self.focus_lock_mode.locks_track() && self.locked_track_id != Some(track_id) {
            self.metrics.focus_updates_suppressed =
                self.metrics.focus_updates_suppressed.saturating_add(1);
            let revision = self.bump_revision()?;
            self.events.push(EuconSyncEvent::FocusChanged {
                track_id: self.locked_track_id,
                disposition: EuconSyncDisposition::SuppressedByTrackLock,
                revision,
            });
            return Ok(EuconSyncDisposition::SuppressedByTrackLock);
        }

        let focus_changed = self.focused_track_id != Some(track_id);
        self.focused_track_id = Some(track_id);

        if !self.config.follow_focus_when_unlocked {
            if focus_changed {
                self.metrics.focus_updates_applied =
                    self.metrics.focus_updates_applied.saturating_add(1);
                let revision = self.bump_revision()?;
                self.events.push(EuconSyncEvent::FocusChanged {
                    track_id: Some(track_id),
                    disposition: EuconSyncDisposition::Applied,
                    revision,
                });
                return Ok(EuconSyncDisposition::Applied);
            }
            return Ok(EuconSyncDisposition::NoChange);
        }

        if self.focus_lock_mode.locks_bank() {
            if focus_changed {
                self.metrics.focus_updates_suppressed =
                    self.metrics.focus_updates_suppressed.saturating_add(1);
                let revision = self.bump_revision()?;
                self.events.push(EuconSyncEvent::FocusChanged {
                    track_id: Some(track_id),
                    disposition: EuconSyncDisposition::SuppressedByBankLock,
                    revision,
                });
                return Ok(EuconSyncDisposition::SuppressedByBankLock);
            }
            return Ok(EuconSyncDisposition::NoChange);
        }

        let visible = self.visible_track_ids_ordered();
        let target_offset = if let Some(pos) = visible.iter().position(|id| *id == track_id) {
            let end = self.bank_offset.saturating_add(self.config.bank_width);
            if pos >= self.bank_offset && pos < end {
                self.bank_offset
            } else {
                let raw = match self.config.bank_align_policy {
                    EuconBankAlignPolicy::SnapToBankBoundary => {
                        (pos / self.config.bank_width) * self.config.bank_width
                    }
                    EuconBankAlignPolicy::MinimalNudge => {
                        if pos < self.bank_offset {
                            pos
                        } else {
                            pos.saturating_add(1).saturating_sub(self.config.bank_width)
                        }
                    }
                };
                raw.min(self.max_bank_offset(visible.len()))
            }
        } else {
            self.bank_offset
        };

        let bank_changed = target_offset != self.bank_offset;
        if !focus_changed && !bank_changed {
            return Ok(EuconSyncDisposition::NoChange);
        }

        let from_offset = self.bank_offset;
        self.bank_offset = target_offset;
        let revision = self.bump_revision()?;
        self.metrics.focus_updates_applied = self.metrics.focus_updates_applied.saturating_add(1);
        if bank_changed {
            self.metrics.bank_moves = self.metrics.bank_moves.saturating_add(1);
            self.events.push(EuconSyncEvent::BankWindowMoved {
                from_offset,
                to_offset: target_offset,
                revision,
            });
        }
        self.events.push(EuconSyncEvent::FocusChanged {
            track_id: Some(track_id),
            disposition: EuconSyncDisposition::Applied,
            revision,
        });
        Ok(EuconSyncDisposition::Applied)
    }

    pub fn nudge_bank(&mut self, delta: i32) -> Result<usize, EuconSyncError> {
        if self.focus_lock_mode.locks_bank() {
            return Err(EuconSyncError::BankLocked {
                mode: self.focus_lock_mode,
            });
        }
        let visible_len = self.visible_track_ids_ordered().len();
        let max_offset = self.max_bank_offset(visible_len);
        let cur_i64 = i64::try_from(self.bank_offset).map_err(|_| {
            EuconSyncError::ArithmeticOverflow("通道库偏移超出整数范围".to_string())
        })?;
        let raw = cur_i64
            .checked_add(i64::from(delta))
            .ok_or_else(|| EuconSyncError::ArithmeticOverflow("通道库偏移计算溢出".to_string()))?;
        let max_i64 = i64::try_from(max_offset)
            .map_err(|_| EuconSyncError::ArithmeticOverflow("最大偏移超出整数范围".to_string()))?;
        let clamped = raw.clamp(0, max_i64);
        let next_offset = usize::try_from(clamped)
            .map_err(|_| EuconSyncError::ArithmeticOverflow("目标通道库偏移无效".to_string()))?;
        if next_offset != self.bank_offset {
            let from_offset = self.bank_offset;
            self.bank_offset = next_offset;
            let revision = self.bump_revision()?;
            self.metrics.bank_moves = self.metrics.bank_moves.saturating_add(1);
            self.events.push(EuconSyncEvent::BankWindowMoved {
                from_offset,
                to_offset: next_offset,
                revision,
            });
        }
        Ok(self.bank_offset)
    }

    pub fn step_bank(&mut self, banks: i32) -> Result<usize, EuconSyncError> {
        let width_i32 = i32::try_from(self.config.bank_width)
            .map_err(|_| EuconSyncError::ArithmeticOverflow("通道库宽度超出范围".to_string()))?;
        let delta = banks
            .checked_mul(width_i32)
            .ok_or_else(|| EuconSyncError::ArithmeticOverflow("整库翻页步长溢出".to_string()))?;
        self.nudge_bank(delta)
    }

    pub fn apply_remote_sync(
        &mut self,
        expected_revision: u64,
        page_id: &str,
        track_id: Option<u32>,
    ) -> Result<EuconSyncSnapshot, EuconSyncError> {
        if expected_revision != self.revision {
            self.metrics.remote_conflicts = self.metrics.remote_conflicts.saturating_add(1);
            return Err(EuconSyncError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        if !self.pages.contains_key(page_id) {
            return Err(EuconSyncError::PageNotFound(page_id.to_string()));
        }
        if let Some(tid) = track_id
            && !self.channels.contains_key(&tid)
        {
            return Err(EuconSyncError::TrackNotFound(tid));
        }
        self.switch_page(page_id)?;
        if let Some(tid) = track_id {
            self.apply_daw_focus(tid)?;
        }
        self.snapshot()
    }

    pub fn validate_invariants(&self) -> Result<(), EuconSyncError> {
        self.config.validate()?;
        if !self.pages.contains_key(&self.active_page_id) {
            return Err(EuconSyncError::InvariantViolation(
                "当前激活软键页面不存在".to_string(),
            ));
        }
        if self.overlay_stack.len() > self.config.max_overlay_depth {
            return Err(EuconSyncError::InvariantViolation(
                "软键浮层栈深度超出配置上限".to_string(),
            ));
        }
        for id in &self.overlay_stack {
            if !self.pages.contains_key(id) {
                return Err(EuconSyncError::InvariantViolation(format!(
                    "软键浮层引用了不存在的页面：{}",
                    id
                )));
            }
        }
        let visible = self.visible_track_ids_ordered();
        let max_offset = self.max_bank_offset(visible.len());
        if self.bank_offset > max_offset {
            return Err(EuconSyncError::InvariantViolation(
                "通道库偏移超出可见轨道上限".to_string(),
            ));
        }
        if self.focus_lock_mode.locks_track() {
            match self.locked_track_id {
                Some(tid) if self.channels.contains_key(&tid) => {}
                _ => {
                    return Err(EuconSyncError::InvariantViolation(
                        "轨道锁定模式下锁定轨道缺失或不存在".to_string(),
                    ));
                }
            }
        } else if self.locked_track_id.is_some() {
            return Err(EuconSyncError::InvariantViolation(
                "非轨道锁定模式下不应保留锁定轨道标识".to_string(),
            ));
        }
        let unique_pages: BTreeSet<&str> = self.page_order.iter().map(String::as_str).collect();
        if unique_pages.len() != self.pages.len() {
            return Err(EuconSyncError::InvariantViolation(
                "软键页面排序索引与注册表不一致".to_string(),
            ));
        }
        Ok(())
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fn feed_bytes(hash: &mut u64, bytes: &[u8]) {
            for b in bytes {
                *hash ^= u64::from(*b);
                *hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        feed_bytes(&mut hash, &self.revision.to_le_bytes());
        feed_bytes(&mut hash, self.active_page_id.as_bytes());
        feed_bytes(&mut hash, &[0xff]);
        for id in &self.overlay_stack {
            feed_bytes(&mut hash, id.as_bytes());
            feed_bytes(&mut hash, &[0xfe]);
        }
        feed_bytes(&mut hash, &self.bank_offset.to_le_bytes());
        feed_bytes(&mut hash, &[self.focus_lock_mode.as_u8()]);
        feed_bytes(
            &mut hash,
            &self.focused_track_id.unwrap_or(u32::MAX).to_le_bytes(),
        );
        feed_bytes(
            &mut hash,
            &self.locked_track_id.unwrap_or(u32::MAX).to_le_bytes(),
        );
        feed_bytes(&mut hash, &[self.config.bank_align_policy.as_u8()]);
        for tid in self.visible_track_ids_ordered() {
            feed_bytes(&mut hash, &tid.to_le_bytes());
        }
        hash
    }

    pub fn snapshot(&self) -> Result<EuconSyncSnapshot, EuconSyncError> {
        let eff_id = self.effective_page_id().to_string();
        let page = self
            .pages
            .get(&eff_id)
            .ok_or_else(|| EuconSyncError::PageNotFound(eff_id.clone()))?;
        let is_track_locked = self.focus_lock_mode.locks_track();
        let mut resolved_softkeys = Vec::new();
        for binding in page.bindings.values() {
            let enabled = !binding.requires_focus_lock || is_track_locked;
            if !enabled && self.config.hide_unavailable_locked_bindings {
                continue;
            }
            resolved_softkeys.push(EuconResolvedSoftkey {
                slot_index: binding.slot_index,
                command_id: binding.command_id.clone(),
                label: binding.label.clone(),
                zone: binding.zone,
                color_index: binding.color_index,
                latched: binding.latched,
                enabled,
            });
        }
        let visible = self.visible_track_ids_ordered();
        let end = self
            .bank_offset
            .saturating_add(self.config.bank_width)
            .min(visible.len());
        let slice = if self.bank_offset <= end {
            visible[self.bank_offset..end].to_vec()
        } else {
            Vec::new()
        };
        Ok(EuconSyncSnapshot {
            revision: self.revision,
            active_page_id: self.active_page_id.clone(),
            effective_page_id: eff_id,
            overlay_depth: self.overlay_stack.len(),
            resolved_softkeys,
            bank_window: EuconBankWindow {
                bank_offset: self.bank_offset,
                bank_width: self.config.bank_width,
                total_visible_channels: visible.len(),
                visible_track_ids: slice,
            },
            focus_lock_mode: self.focus_lock_mode,
            focused_track_id: self.focused_track_id,
            locked_track_id: self.locked_track_id,
            fingerprint: self.canonical_fingerprint(),
        })
    }
}

#[cfg(test)]
mod tests;
