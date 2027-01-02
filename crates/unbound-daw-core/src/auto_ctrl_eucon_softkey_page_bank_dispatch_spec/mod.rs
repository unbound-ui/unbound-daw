use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_BANKS: usize = 16;
const MAX_PAGES_PER_BANK: usize = 32;
const MAX_SLOTS_PER_PAGE: usize = 24;
const MAX_MACROS: usize = 128;
const MAX_MACRO_STEPS: usize = 32;
const MAX_HISTORY_LEN: usize = 64;
const MAX_AUDIT_LEN: usize = 256;
const MAX_ID_BYTES: usize = 64;
const MAX_LABEL_BYTES: usize = 64;
const MAX_SHORT_LABEL_CHARS: usize = 8;
const MAX_MACRO_TIMEOUT_MS: u32 = 60_000;
const MAX_LED_BRIGHTNESS: u8 = 100;
const MAX_DISPATCH_PRIORITY: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconSoftkeySpecError {
    InvalidId(String),
    InvalidLabel(String),
    InvalidBankLayout {
        bank_id: String,
        reason: String,
    },
    BankLimitExceeded {
        limit: usize,
    },
    DuplicateBank(String),
    UnknownBank(String),
    PageLimitExceeded {
        bank_id: String,
        limit: usize,
    },
    DuplicatePage {
        bank_id: String,
        page_id: String,
    },
    UnknownPage {
        bank_id: String,
        page_id: String,
    },
    SlotOutOfRange {
        slot_index: usize,
        page_slots: usize,
    },
    InvalidSurfaceSlots(usize),
    DuplicateMacro(String),
    UnknownMacro(String),
    MacroLimitExceeded {
        limit: usize,
    },
    EmptyMacroSteps(String),
    MacroStepLimitExceeded {
        macro_id: String,
        limit: usize,
    },
    InvalidMacroTimeout {
        macro_id: String,
        timeout_ms: u32,
    },
    InvalidDispatchPriority(u8),
    InvalidLedBrightness(u8),
    InvalidPageJumpTarget {
        target: String,
    },
    ContextMismatch {
        key_id: String,
        actual: EuconFocusContext,
    },
    KeyDisabled {
        bank_id: String,
        page_id: String,
        slot_index: usize,
    },
    KeyLocked {
        bank_id: String,
        page_id: String,
        slot_index: usize,
    },
    SurfaceOffline(String),
    EmptyNavigationHistory,
    EmptyBankSet,
    NoMatchingContextBinding(String),
}

impl fmt::Display for EuconSoftkeySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(value) => write!(f, "非法标识符: {}", value),
            Self::InvalidLabel(value) => write!(f, "非法显示标签: {}", value),
            Self::InvalidBankLayout { bank_id, reason } => {
                write!(f, "页库 {} 布局无效: {}", bank_id, reason)
            }
            Self::BankLimitExceeded { limit } => {
                write!(f, "页库数量超出上限 {}", limit)
            }
            Self::DuplicateBank(bank_id) => write!(f, "重复注册的页库: {}", bank_id),
            Self::UnknownBank(bank_id) => write!(f, "未知页库: {}", bank_id),
            Self::PageLimitExceeded { bank_id, limit } => {
                write!(f, "页库 {} 分页数量超出上限 {}", bank_id, limit)
            }
            Self::DuplicatePage { bank_id, page_id } => {
                write!(f, "页库 {} 中存在重复分页: {}", bank_id, page_id)
            }
            Self::UnknownPage { bank_id, page_id } => {
                write!(f, "页库 {} 中不存在分页: {}", bank_id, page_id)
            }
            Self::SlotOutOfRange {
                slot_index,
                page_slots,
            } => write!(
                f,
                "软键槽位 {} 超出当前分页槽位范围 0..{}",
                slot_index, page_slots
            ),
            Self::InvalidSurfaceSlots(count) => {
                write!(
                    f,
                    "控台单页软键槽位数 {} 无效，必须在 1..={}",
                    count, MAX_SLOTS_PER_PAGE
                )
            }
            Self::DuplicateMacro(macro_id) => write!(f, "重复注册的宏: {}", macro_id),
            Self::UnknownMacro(macro_id) => write!(f, "未知宏: {}", macro_id),
            Self::MacroLimitExceeded { limit } => {
                write!(f, "宏数量超出上限 {}", limit)
            }
            Self::EmptyMacroSteps(macro_id) => {
                write!(f, "宏 {} 至少需要包含一个执行步骤", macro_id)
            }
            Self::MacroStepLimitExceeded { macro_id, limit } => {
                write!(f, "宏 {} 步骤数量超出上限 {}", macro_id, limit)
            }
            Self::InvalidMacroTimeout {
                macro_id,
                timeout_ms,
            } => write!(
                f,
                "宏 {} 超时值 {}ms 无效，必须在 1..={}ms",
                macro_id, timeout_ms, MAX_MACRO_TIMEOUT_MS
            ),
            Self::InvalidDispatchPriority(priority) => {
                write!(
                    f,
                    "分派优先级 {} 无效，必须在 0..={}",
                    priority, MAX_DISPATCH_PRIORITY
                )
            }
            Self::InvalidLedBrightness(brightness) => {
                write!(
                    f,
                    "LED 亮度 {} 无效，必须在 0..={}",
                    brightness, MAX_LED_BRIGHTNESS
                )
            }
            Self::InvalidPageJumpTarget { target } => {
                write!(f, "分页跳转目标无效: {}", target)
            }
            Self::ContextMismatch { key_id, actual } => {
                write!(f, "软键 {} 不支持当前上下文 {}", key_id, actual.label())
            }
            Self::KeyDisabled {
                bank_id,
                page_id,
                slot_index,
            } => write!(
                f,
                "页库 {} 分页 {} 槽位 {} 已禁用",
                bank_id, page_id, slot_index
            ),
            Self::KeyLocked {
                bank_id,
                page_id,
                slot_index,
            } => write!(
                f,
                "页库 {} 分页 {} 槽位 {} 已锁定",
                bank_id, page_id, slot_index
            ),
            Self::SurfaceOffline(surface_id) => {
                write!(f, "控台设备 {} 当前离线，无法分派指令", surface_id)
            }
            Self::EmptyNavigationHistory => write!(f, "导航历史为空，无法返回上一页"),
            Self::EmptyBankSet => write!(f, "尚未注册任何可用页库"),
            Self::NoMatchingContextBinding(value) => {
                write!(f, "上下文自动分页绑定无效: {}", value)
            }
        }
    }
}

impl Error for EuconSoftkeySpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EuconFocusContext {
    Global,
    Track,
    Plugin,
    Automation,
    Transport,
    Mixer,
    MidiEditor,
    ClipEditing,
    Monitoring,
    Snapshot,
}

impl EuconFocusContext {
    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Track => "轨道",
            Self::Plugin => "插件",
            Self::Automation => "自动化",
            Self::Transport => "走带",
            Self::Mixer => "混音台",
            Self::MidiEditor => "MIDI 编辑",
            Self::ClipEditing => "片段编辑",
            Self::Monitoring => "监听",
            Self::Snapshot => "快照",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EuconSoftkeyLedColor {
    Off,
    Green,
    Amber,
    Red,
    Blue,
    Cyan,
    Magenta,
    White,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EuconLedPattern {
    Solid,
    SlowBlink,
    FastBlink,
    Pulse,
    DoubleFlash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EuconLedState {
    pub color: EuconSoftkeyLedColor,
    pub pattern: EuconLedPattern,
    pub brightness: u8,
}

impl EuconLedState {
    pub fn new(
        color: EuconSoftkeyLedColor,
        pattern: EuconLedPattern,
        brightness: u8,
    ) -> Result<Self, EuconSoftkeySpecError> {
        if brightness > MAX_LED_BRIGHTNESS {
            return Err(EuconSoftkeySpecError::InvalidLedBrightness(brightness));
        }
        Ok(Self {
            color,
            pattern,
            brightness,
        })
    }

    pub fn off() -> Self {
        Self {
            color: EuconSoftkeyLedColor::Off,
            pattern: EuconLedPattern::Solid,
            brightness: 0,
        }
    }

    pub fn solid(
        color: EuconSoftkeyLedColor,
        brightness: u8,
    ) -> Result<Self, EuconSoftkeySpecError> {
        Self::new(color, EuconLedPattern::Solid, brightness)
    }

    pub fn validate(&self) -> Result<(), EuconSoftkeySpecError> {
        if self.brightness > MAX_LED_BRIGHTNESS {
            return Err(EuconSoftkeySpecError::InvalidLedBrightness(self.brightness));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconSurfaceProfile {
    ArtistControl,
    ArtistMix,
    AvidS3,
    AvidS6,
    Custom { name: String, slots_per_page: usize },
}

impl EuconSurfaceProfile {
    pub fn slots_per_page(&self) -> usize {
        match self {
            Self::ArtistControl | Self::ArtistMix => 8,
            Self::AvidS3 => 16,
            Self::AvidS6 => 24,
            Self::Custom { slots_per_page, .. } => *slots_per_page,
        }
    }

    pub fn validate(&self) -> Result<(), EuconSoftkeySpecError> {
        if let Self::Custom {
            name,
            slots_per_page,
        } = self
        {
            validate_label(name)?;
            if *slots_per_page == 0 || *slots_per_page > MAX_SLOTS_PER_PAGE {
                return Err(EuconSoftkeySpecError::InvalidSurfaceSlots(*slots_per_page));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EuconBankSwitchMode {
    Absolute,
    Next,
    Previous,
    WrapNext,
    WrapPrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EuconPageSwitchMode {
    Absolute,
    Next,
    Previous,
    WrapNext,
    WrapPrevious,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EuconModifierState {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub opt: bool,
}

impl EuconModifierState {
    pub fn plain() -> Self {
        Self::default()
    }

    pub fn with_shift() -> Self {
        Self {
            shift: true,
            ctrl: false,
            alt: false,
            opt: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconSoftkeyAction {
    NoOp,
    Command {
        command_id: String,
        toggle: bool,
    },
    Macro {
        macro_id: String,
    },
    SwitchPage {
        page_id: String,
    },
    SwitchBank {
        bank_id: String,
        initial_page_id: Option<String>,
    },
    MomentaryContext {
        context: EuconFocusContext,
    },
    ToggleLock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconMacroStepKind {
    InvokeCommand { command_id: String },
    DelayMs(u32),
    SwitchContext { context: EuconFocusContext },
    SetLedOverride { state: EuconLedState },
    EmitFeedback { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconMacroStep {
    pub kind: EuconMacroStepKind,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconMacroSpec {
    pub macro_id: String,
    pub label: String,
    pub required_context: Option<EuconFocusContext>,
    pub priority: u8,
    pub timeout_ms: u32,
    pub steps: Vec<EuconMacroStep>,
}

impl EuconMacroSpec {
    pub fn validate(&self) -> Result<(), EuconSoftkeySpecError> {
        validate_id(&self.macro_id)?;
        validate_label(&self.label)?;
        if self.priority > MAX_DISPATCH_PRIORITY {
            return Err(EuconSoftkeySpecError::InvalidDispatchPriority(
                self.priority,
            ));
        }
        if self.timeout_ms == 0 || self.timeout_ms > MAX_MACRO_TIMEOUT_MS {
            return Err(EuconSoftkeySpecError::InvalidMacroTimeout {
                macro_id: self.macro_id.clone(),
                timeout_ms: self.timeout_ms,
            });
        }
        if self.steps.is_empty() {
            return Err(EuconSoftkeySpecError::EmptyMacroSteps(
                self.macro_id.clone(),
            ));
        }
        if self.steps.len() > MAX_MACRO_STEPS {
            return Err(EuconSoftkeySpecError::MacroStepLimitExceeded {
                macro_id: self.macro_id.clone(),
                limit: MAX_MACRO_STEPS,
            });
        }
        for step in &self.steps {
            match &step.kind {
                EuconMacroStepKind::InvokeCommand { command_id } => validate_id(command_id)?,
                EuconMacroStepKind::SetLedOverride { state } => state.validate()?,
                EuconMacroStepKind::EmitFeedback { message } => validate_label(message)?,
                EuconMacroStepKind::DelayMs(_) | EuconMacroStepKind::SwitchContext { .. } => {}
            }
        }
        Ok(())
    }

    pub fn total_delay_ms(&self) -> u64 {
        let mut total = 0u64;
        for step in &self.steps {
            if let EuconMacroStepKind::DelayMs(ms) = step.kind {
                total = total.saturating_add(u64::from(ms));
            }
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSoftkeyBinding {
    pub slot_index: usize,
    pub key_id: String,
    pub label: String,
    pub short_label: String,
    pub allowed_contexts: BTreeSet<EuconFocusContext>,
    pub action: EuconSoftkeyAction,
    pub shift_action: Option<EuconSoftkeyAction>,
    pub idle_led: EuconLedState,
    pub active_led: EuconLedState,
    pub disabled_led: EuconLedState,
    pub enabled: bool,
    pub locked: bool,
}

impl EuconSoftkeyBinding {
    pub fn supports_context(&self, context: EuconFocusContext) -> bool {
        if self.allowed_contexts.is_empty() {
            return true;
        }
        self.allowed_contexts.contains(&context)
            || self.allowed_contexts.contains(&EuconFocusContext::Global)
    }

    pub fn effective_action(&self, modifiers: EuconModifierState) -> &EuconSoftkeyAction {
        if modifiers.shift
            && let Some(shift_action) = &self.shift_action
        {
            return shift_action;
        }
        &self.action
    }

    pub fn validate(&self, page_slots: usize) -> Result<(), EuconSoftkeySpecError> {
        if self.slot_index >= page_slots {
            return Err(EuconSoftkeySpecError::SlotOutOfRange {
                slot_index: self.slot_index,
                page_slots,
            });
        }
        validate_id(&self.key_id)?;
        validate_label(&self.label)?;
        if self.short_label.trim().is_empty()
            || self.short_label.chars().count() > MAX_SHORT_LABEL_CHARS
        {
            return Err(EuconSoftkeySpecError::InvalidLabel(
                self.short_label.clone(),
            ));
        }
        self.idle_led.validate()?;
        self.active_led.validate()?;
        self.disabled_led.validate()?;
        validate_action(&self.action)?;
        if let Some(shift_action) = &self.shift_action {
            validate_action(shift_action)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSoftkeyPage {
    pub page_id: String,
    pub label: String,
    pub slots_per_page: usize,
    pub preferred_context: Option<EuconFocusContext>,
    pub bindings: BTreeMap<usize, EuconSoftkeyBinding>,
}

impl EuconSoftkeyPage {
    pub fn new(
        page_id: impl Into<String>,
        label: impl Into<String>,
        slots_per_page: usize,
        preferred_context: Option<EuconFocusContext>,
    ) -> Result<Self, EuconSoftkeySpecError> {
        let page_id = page_id.into();
        let label = label.into();
        validate_id(&page_id)?;
        validate_label(&label)?;
        if slots_per_page == 0 || slots_per_page > MAX_SLOTS_PER_PAGE {
            return Err(EuconSoftkeySpecError::InvalidSurfaceSlots(slots_per_page));
        }
        Ok(Self {
            page_id,
            label,
            slots_per_page,
            preferred_context,
            bindings: BTreeMap::new(),
        })
    }

    pub fn insert_binding(
        &mut self,
        binding: EuconSoftkeyBinding,
    ) -> Result<(), EuconSoftkeySpecError> {
        binding.validate(self.slots_per_page)?;
        self.bindings.insert(binding.slot_index, binding);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), EuconSoftkeySpecError> {
        validate_id(&self.page_id)?;
        validate_label(&self.label)?;
        if self.slots_per_page == 0 || self.slots_per_page > MAX_SLOTS_PER_PAGE {
            return Err(EuconSoftkeySpecError::InvalidSurfaceSlots(
                self.slots_per_page,
            ));
        }
        for (slot_key, binding) in &self.bindings {
            if *slot_key != binding.slot_index {
                return Err(EuconSoftkeySpecError::SlotOutOfRange {
                    slot_index: binding.slot_index,
                    page_slots: self.slots_per_page,
                });
            }
            binding.validate(self.slots_per_page)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSoftkeyBank {
    pub bank_id: String,
    pub label: String,
    pub page_order: Vec<String>,
    pub pages: BTreeMap<String, EuconSoftkeyPage>,
}

impl EuconSoftkeyBank {
    pub fn new(
        bank_id: impl Into<String>,
        label: impl Into<String>,
    ) -> Result<Self, EuconSoftkeySpecError> {
        let bank_id = bank_id.into();
        let label = label.into();
        validate_id(&bank_id)?;
        validate_label(&label)?;
        Ok(Self {
            bank_id,
            label,
            page_order: Vec::new(),
            pages: BTreeMap::new(),
        })
    }

    pub fn add_page(&mut self, page: EuconSoftkeyPage) -> Result<(), EuconSoftkeySpecError> {
        if self.pages.len() >= MAX_PAGES_PER_BANK {
            return Err(EuconSoftkeySpecError::PageLimitExceeded {
                bank_id: self.bank_id.clone(),
                limit: MAX_PAGES_PER_BANK,
            });
        }
        page.validate()?;
        if self.pages.contains_key(&page.page_id) {
            return Err(EuconSoftkeySpecError::DuplicatePage {
                bank_id: self.bank_id.clone(),
                page_id: page.page_id,
            });
        }
        let page_id = page.page_id.clone();
        self.pages.insert(page_id.clone(), page);
        self.page_order.push(page_id);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), EuconSoftkeySpecError> {
        validate_id(&self.bank_id)?;
        validate_label(&self.label)?;
        if self.pages.is_empty() || self.page_order.is_empty() {
            return Err(EuconSoftkeySpecError::InvalidBankLayout {
                bank_id: self.bank_id.clone(),
                reason: "页库至少需要包含一个分页".to_string(),
            });
        }
        if self.pages.len() > MAX_PAGES_PER_BANK {
            return Err(EuconSoftkeySpecError::PageLimitExceeded {
                bank_id: self.bank_id.clone(),
                limit: MAX_PAGES_PER_BANK,
            });
        }
        let mut seen = BTreeSet::new();
        for page_id in &self.page_order {
            if !seen.insert(page_id.clone()) {
                return Err(EuconSoftkeySpecError::DuplicatePage {
                    bank_id: self.bank_id.clone(),
                    page_id: page_id.clone(),
                });
            }
            if !self.pages.contains_key(page_id) {
                return Err(EuconSoftkeySpecError::UnknownPage {
                    bank_id: self.bank_id.clone(),
                    page_id: page_id.clone(),
                });
            }
        }
        if seen.len() != self.pages.len() {
            return Err(EuconSoftkeySpecError::InvalidBankLayout {
                bank_id: self.bank_id.clone(),
                reason: "分页顺序列表与分页映射表不一致".to_string(),
            });
        }
        for page in self.pages.values() {
            page.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconNavigationEntry {
    pub bank_id: String,
    pub page_id: String,
    pub context: EuconFocusContext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconLedSlotSnapshot {
    pub slot_index: usize,
    pub key_id: String,
    pub display_label: String,
    pub led: EuconLedState,
    pub available: bool,
    pub toggled: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconLedFrame {
    pub surface_id: String,
    pub bank_id: String,
    pub page_id: String,
    pub context: EuconFocusContext,
    pub slots: BTreeMap<usize, EuconLedSlotSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconDispatchOutcome {
    NoOp {
        key_id: String,
    },
    CommandDispatched {
        key_id: String,
        command_id: String,
        toggled: Option<bool>,
    },
    MacroDispatched {
        key_id: String,
        macro_id: String,
        steps: Vec<EuconMacroStep>,
        total_delay_ms: u64,
        priority: u8,
    },
    PageSwitched {
        from_page_id: String,
        to_page_id: String,
    },
    BankSwitched {
        from_bank_id: String,
        to_bank_id: String,
        to_page_id: String,
    },
    ContextChanged {
        from: EuconFocusContext,
        to: EuconFocusContext,
    },
    LockToggled {
        key_id: String,
        locked: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconDispatchAuditRecord {
    pub sequence: u64,
    pub bank_id: String,
    pub page_id: String,
    pub slot_index: usize,
    pub context: EuconFocusContext,
    pub modifiers: EuconModifierState,
    pub outcome_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSoftkeyDispatcher {
    surface_id: String,
    profile: EuconSurfaceProfile,
    online: bool,
    bank_order: Vec<String>,
    banks: BTreeMap<String, EuconSoftkeyBank>,
    macros: BTreeMap<String, EuconMacroSpec>,
    active_bank_id: String,
    active_page_id: String,
    active_context: EuconFocusContext,
    toggle_states: BTreeMap<String, bool>,
    context_auto_page: BTreeMap<EuconFocusContext, (String, String)>,
    led_overrides: BTreeMap<(String, String, usize), EuconLedState>,
    history: Vec<EuconNavigationEntry>,
    audit_log: Vec<EuconDispatchAuditRecord>,
    next_sequence: u64,
}

impl EuconSoftkeyDispatcher {
    pub fn new(
        surface_id: impl Into<String>,
        profile: EuconSurfaceProfile,
    ) -> Result<Self, EuconSoftkeySpecError> {
        let surface_id = surface_id.into();
        validate_id(&surface_id)?;
        profile.validate()?;
        Ok(Self {
            surface_id,
            profile,
            online: true,
            bank_order: Vec::new(),
            banks: BTreeMap::new(),
            macros: BTreeMap::new(),
            active_bank_id: String::new(),
            active_page_id: String::new(),
            active_context: EuconFocusContext::Global,
            toggle_states: BTreeMap::new(),
            context_auto_page: BTreeMap::new(),
            led_overrides: BTreeMap::new(),
            history: Vec::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn surface_id(&self) -> &str {
        &self.surface_id
    }

    pub fn profile(&self) -> &EuconSurfaceProfile {
        &self.profile
    }

    pub fn is_online(&self) -> bool {
        self.online
    }

    pub fn set_online(&mut self, online: bool) {
        self.online = online;
    }

    pub fn active_location(&self) -> (&str, &str, EuconFocusContext) {
        (
            &self.active_bank_id,
            &self.active_page_id,
            self.active_context,
        )
    }

    pub fn history(&self) -> &[EuconNavigationEntry] {
        &self.history
    }

    pub fn audit_log(&self) -> &[EuconDispatchAuditRecord] {
        &self.audit_log
    }

    pub fn register_bank(&mut self, bank: EuconSoftkeyBank) -> Result<(), EuconSoftkeySpecError> {
        if self.banks.len() >= MAX_BANKS {
            return Err(EuconSoftkeySpecError::BankLimitExceeded { limit: MAX_BANKS });
        }
        bank.validate()?;
        let max_slots = self.profile.slots_per_page();
        for page in bank.pages.values() {
            if page.slots_per_page > max_slots {
                return Err(EuconSoftkeySpecError::InvalidBankLayout {
                    bank_id: bank.bank_id.clone(),
                    reason: format!(
                        "分页 {} 的槽位数 {} 超过控台能力 {}",
                        page.page_id, page.slots_per_page, max_slots
                    ),
                });
            }
        }
        if self.banks.contains_key(&bank.bank_id) {
            return Err(EuconSoftkeySpecError::DuplicateBank(bank.bank_id));
        }
        let bank_id = bank.bank_id.clone();
        let first_page = bank.page_order[0].clone();
        self.banks.insert(bank_id.clone(), bank);
        self.bank_order.push(bank_id.clone());
        if self.active_bank_id.is_empty() {
            self.active_bank_id = bank_id;
            self.active_page_id = first_page;
        }
        Ok(())
    }

    pub fn register_macro(&mut self, spec: EuconMacroSpec) -> Result<(), EuconSoftkeySpecError> {
        if self.macros.len() >= MAX_MACROS {
            return Err(EuconSoftkeySpecError::MacroLimitExceeded { limit: MAX_MACROS });
        }
        spec.validate()?;
        if self.macros.contains_key(&spec.macro_id) {
            return Err(EuconSoftkeySpecError::DuplicateMacro(spec.macro_id));
        }
        self.macros.insert(spec.macro_id.clone(), spec);
        Ok(())
    }

    pub fn bind_context_auto_page(
        &mut self,
        context: EuconFocusContext,
        bank_id: impl Into<String>,
        page_id: impl Into<String>,
    ) -> Result<(), EuconSoftkeySpecError> {
        let bank_id = bank_id.into();
        let page_id = page_id.into();
        let bank = self
            .banks
            .get(&bank_id)
            .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(bank_id.clone()))?;
        if !bank.pages.contains_key(&page_id) {
            return Err(EuconSoftkeySpecError::UnknownPage { bank_id, page_id });
        }
        self.context_auto_page.insert(context, (bank_id, page_id));
        Ok(())
    }

    pub fn set_context(
        &mut self,
        context: EuconFocusContext,
    ) -> Result<Option<(String, String)>, EuconSoftkeySpecError> {
        let prev_context = self.active_context;
        self.active_context = context;
        if let Some((bank_id, page_id)) = self.context_auto_page.get(&context).cloned() {
            if !self.banks.contains_key(&bank_id) {
                return Err(EuconSoftkeySpecError::NoMatchingContextBinding(bank_id));
            }
            if bank_id != self.active_bank_id || page_id != self.active_page_id {
                self.push_history(
                    self.active_bank_id.clone(),
                    self.active_page_id.clone(),
                    prev_context,
                );
                self.active_bank_id = bank_id.clone();
                self.active_page_id = page_id.clone();
                return Ok(Some((bank_id, page_id)));
            }
        }
        Ok(None)
    }

    pub fn switch_bank(
        &mut self,
        mode: EuconBankSwitchMode,
        target_bank_id: Option<&str>,
    ) -> Result<(String, String), EuconSoftkeySpecError> {
        if self.bank_order.is_empty() {
            return Err(EuconSoftkeySpecError::EmptyBankSet);
        }
        let current_idx = match self
            .bank_order
            .iter()
            .position(|id| id == &self.active_bank_id)
        {
            Some(idx) => idx,
            None => 0,
        };
        let len = self.bank_order.len();
        let next_bank_id = match mode {
            EuconBankSwitchMode::Absolute => {
                let target =
                    target_bank_id.ok_or_else(|| EuconSoftkeySpecError::InvalidPageJumpTarget {
                        target: "缺少目标页库标识".to_string(),
                    })?;
                if !self.banks.contains_key(target) {
                    return Err(EuconSoftkeySpecError::UnknownBank(target.to_string()));
                }
                target.to_string()
            }
            EuconBankSwitchMode::Next => {
                let next_idx = (current_idx + 1).min(len - 1);
                self.bank_order[next_idx].clone()
            }
            EuconBankSwitchMode::Previous => {
                let prev_idx = current_idx.saturating_sub(1);
                self.bank_order[prev_idx].clone()
            }
            EuconBankSwitchMode::WrapNext => self.bank_order[(current_idx + 1) % len].clone(),
            EuconBankSwitchMode::WrapPrevious => {
                self.bank_order[(current_idx + len - 1) % len].clone()
            }
        };
        let next_bank = self
            .banks
            .get(&next_bank_id)
            .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(next_bank_id.clone()))?;
        let next_page_id = next_bank.page_order[0].clone();
        if next_bank_id != self.active_bank_id || next_page_id != self.active_page_id {
            self.push_history(
                self.active_bank_id.clone(),
                self.active_page_id.clone(),
                self.active_context,
            );
            self.active_bank_id = next_bank_id.clone();
            self.active_page_id = next_page_id.clone();
        }
        Ok((next_bank_id, next_page_id))
    }

    pub fn switch_page(
        &mut self,
        mode: EuconPageSwitchMode,
        target_page_id: Option<&str>,
    ) -> Result<String, EuconSoftkeySpecError> {
        if self.bank_order.is_empty() {
            return Err(EuconSoftkeySpecError::EmptyBankSet);
        }
        let bank = self
            .banks
            .get(&self.active_bank_id)
            .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(self.active_bank_id.clone()))?;
        let len = bank.page_order.len();
        let current_idx = match bank
            .page_order
            .iter()
            .position(|id| id == &self.active_page_id)
        {
            Some(idx) => idx,
            None => 0,
        };
        let next_page_id = match mode {
            EuconPageSwitchMode::Absolute => {
                let target =
                    target_page_id.ok_or_else(|| EuconSoftkeySpecError::InvalidPageJumpTarget {
                        target: "缺少目标分页标识".to_string(),
                    })?;
                if !bank.pages.contains_key(target) {
                    return Err(EuconSoftkeySpecError::UnknownPage {
                        bank_id: self.active_bank_id.clone(),
                        page_id: target.to_string(),
                    });
                }
                target.to_string()
            }
            EuconPageSwitchMode::Next => bank.page_order[(current_idx + 1).min(len - 1)].clone(),
            EuconPageSwitchMode::Previous => bank.page_order[current_idx.saturating_sub(1)].clone(),
            EuconPageSwitchMode::WrapNext => bank.page_order[(current_idx + 1) % len].clone(),
            EuconPageSwitchMode::WrapPrevious => {
                bank.page_order[(current_idx + len - 1) % len].clone()
            }
            EuconPageSwitchMode::First => bank.page_order[0].clone(),
            EuconPageSwitchMode::Last => bank.page_order[len - 1].clone(),
        };
        if next_page_id != self.active_page_id {
            self.push_history(
                self.active_bank_id.clone(),
                self.active_page_id.clone(),
                self.active_context,
            );
            self.active_page_id = next_page_id.clone();
        }
        Ok(next_page_id)
    }

    pub fn go_back(&mut self) -> Result<EuconNavigationEntry, EuconSoftkeySpecError> {
        let entry = self
            .history
            .pop()
            .ok_or(EuconSoftkeySpecError::EmptyNavigationHistory)?;
        let bank = self
            .banks
            .get(&entry.bank_id)
            .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(entry.bank_id.clone()))?;
        if !bank.pages.contains_key(&entry.page_id) {
            return Err(EuconSoftkeySpecError::UnknownPage {
                bank_id: entry.bank_id,
                page_id: entry.page_id,
            });
        }
        self.active_bank_id = entry.bank_id.clone();
        self.active_page_id = entry.page_id.clone();
        self.active_context = entry.context;
        Ok(entry)
    }

    pub fn set_led_override(
        &mut self,
        bank_id: impl Into<String>,
        page_id: impl Into<String>,
        slot_index: usize,
        state: EuconLedState,
    ) -> Result<(), EuconSoftkeySpecError> {
        let bank_id = bank_id.into();
        let page_id = page_id.into();
        state.validate()?;
        let page = self.get_page(&bank_id, &page_id)?;
        if slot_index >= page.slots_per_page {
            return Err(EuconSoftkeySpecError::SlotOutOfRange {
                slot_index,
                page_slots: page.slots_per_page,
            });
        }
        self.led_overrides
            .insert((bank_id, page_id, slot_index), state);
        Ok(())
    }

    pub fn clear_led_override(&mut self, bank_id: &str, page_id: &str, slot_index: usize) -> bool {
        self.led_overrides
            .remove(&(bank_id.to_string(), page_id.to_string(), slot_index))
            .is_some()
    }

    pub fn press_softkey(
        &mut self,
        slot_index: usize,
        modifiers: EuconModifierState,
    ) -> Result<EuconDispatchOutcome, EuconSoftkeySpecError> {
        if !self.online {
            return Err(EuconSoftkeySpecError::SurfaceOffline(
                self.surface_id.clone(),
            ));
        }
        if self.bank_order.is_empty() {
            return Err(EuconSoftkeySpecError::EmptyBankSet);
        }
        let origin_bank = self.active_bank_id.clone();
        let origin_page = self.active_page_id.clone();
        let origin_context = self.active_context;

        let (key_id, enabled, locked, supports_ctx, action) = {
            let page = self.get_page(&origin_bank, &origin_page)?;
            if slot_index >= page.slots_per_page {
                return Err(EuconSoftkeySpecError::SlotOutOfRange {
                    slot_index,
                    page_slots: page.slots_per_page,
                });
            }
            let Some(binding) = page.bindings.get(&slot_index) else {
                let outcome = EuconDispatchOutcome::NoOp {
                    key_id: format!("slot-{}", slot_index),
                };
                self.record_audit(
                    origin_bank,
                    origin_page,
                    slot_index,
                    origin_context,
                    modifiers,
                    "空槽位忽略",
                );
                return Ok(outcome);
            };
            (
                binding.key_id.clone(),
                binding.enabled,
                binding.locked,
                binding.supports_context(origin_context),
                binding.effective_action(modifiers).clone(),
            )
        };

        if !enabled {
            return Err(EuconSoftkeySpecError::KeyDisabled {
                bank_id: origin_bank,
                page_id: origin_page,
                slot_index,
            });
        }
        if locked && !matches!(action, EuconSoftkeyAction::ToggleLock) {
            return Err(EuconSoftkeySpecError::KeyLocked {
                bank_id: origin_bank,
                page_id: origin_page,
                slot_index,
            });
        }
        if !supports_ctx {
            return Err(EuconSoftkeySpecError::ContextMismatch {
                key_id,
                actual: origin_context,
            });
        }

        let (outcome, summary) = match action {
            EuconSoftkeyAction::NoOp => {
                (EuconDispatchOutcome::NoOp { key_id }, "无操作".to_string())
            }
            EuconSoftkeyAction::Command { command_id, toggle } => {
                let toggled = if toggle {
                    let prev = match self.toggle_states.get(&command_id).copied() {
                        Some(val) => val,
                        None => false,
                    };
                    let next = !prev;
                    self.toggle_states.insert(command_id.clone(), next);
                    Some(next)
                } else {
                    None
                };
                let summary = format!("分派指令 {}", command_id);
                (
                    EuconDispatchOutcome::CommandDispatched {
                        key_id,
                        command_id,
                        toggled,
                    },
                    summary,
                )
            }
            EuconSoftkeyAction::Macro { macro_id } => {
                let spec = self
                    .macros
                    .get(&macro_id)
                    .ok_or_else(|| EuconSoftkeySpecError::UnknownMacro(macro_id.clone()))?
                    .clone();
                if let Some(required) = spec.required_context
                    && required != origin_context
                {
                    return Err(EuconSoftkeySpecError::ContextMismatch {
                        key_id,
                        actual: origin_context,
                    });
                }
                let total_delay_ms = spec.total_delay_ms();
                let summary = format!("分派宏 {} ({} 步)", macro_id, spec.steps.len());
                (
                    EuconDispatchOutcome::MacroDispatched {
                        key_id,
                        macro_id,
                        steps: spec.steps,
                        total_delay_ms,
                        priority: spec.priority,
                    },
                    summary,
                )
            }
            EuconSoftkeyAction::SwitchPage { page_id } => {
                let to_page_id = self.switch_page(EuconPageSwitchMode::Absolute, Some(&page_id))?;
                let summary = format!("切换分页 {} -> {}", origin_page, to_page_id);
                (
                    EuconDispatchOutcome::PageSwitched {
                        from_page_id: origin_page.clone(),
                        to_page_id,
                    },
                    summary,
                )
            }
            EuconSoftkeyAction::SwitchBank {
                bank_id,
                initial_page_id,
            } => {
                let target_bank = self
                    .banks
                    .get(&bank_id)
                    .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(bank_id.clone()))?;
                let to_page_id = match initial_page_id {
                    Some(page_id) => {
                        if !target_bank.pages.contains_key(&page_id) {
                            return Err(EuconSoftkeySpecError::UnknownPage {
                                bank_id: bank_id.clone(),
                                page_id,
                            });
                        }
                        page_id
                    }
                    None => target_bank.page_order[0].clone(),
                };
                self.push_history(origin_bank.clone(), origin_page.clone(), origin_context);
                self.active_bank_id = bank_id.clone();
                self.active_page_id = to_page_id.clone();
                let summary = format!("切换页库 {} -> {}/{}", origin_bank, bank_id, to_page_id);
                (
                    EuconDispatchOutcome::BankSwitched {
                        from_bank_id: origin_bank.clone(),
                        to_bank_id: bank_id,
                        to_page_id,
                    },
                    summary,
                )
            }
            EuconSoftkeyAction::MomentaryContext { context } => {
                self.active_context = context;
                let summary = format!(
                    "切换上下文 {} -> {}",
                    origin_context.label(),
                    context.label()
                );
                (
                    EuconDispatchOutcome::ContextChanged {
                        from: origin_context,
                        to: context,
                    },
                    summary,
                )
            }
            EuconSoftkeyAction::ToggleLock => {
                let next_locked = {
                    let bank = self
                        .banks
                        .get_mut(&origin_bank)
                        .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(origin_bank.clone()))?;
                    let page = bank.pages.get_mut(&origin_page).ok_or_else(|| {
                        EuconSoftkeySpecError::UnknownPage {
                            bank_id: origin_bank.clone(),
                            page_id: origin_page.clone(),
                        }
                    })?;
                    let binding = page.bindings.get_mut(&slot_index).ok_or_else(|| {
                        EuconSoftkeySpecError::SlotOutOfRange {
                            slot_index,
                            page_slots: page.slots_per_page,
                        }
                    })?;
                    binding.locked = !binding.locked;
                    binding.locked
                };
                let summary = if next_locked {
                    format!("锁定软键 {}", key_id)
                } else {
                    format!("解锁软键 {}", key_id)
                };
                (
                    EuconDispatchOutcome::LockToggled {
                        key_id,
                        locked: next_locked,
                    },
                    summary,
                )
            }
        };

        self.record_audit(
            origin_bank,
            origin_page,
            slot_index,
            origin_context,
            modifiers,
            &summary,
        );
        Ok(outcome)
    }

    pub fn render_led_frame(
        &self,
        modifiers: EuconModifierState,
    ) -> Result<EuconLedFrame, EuconSoftkeySpecError> {
        if self.bank_order.is_empty() {
            return Err(EuconSoftkeySpecError::EmptyBankSet);
        }
        let page = self.get_page(&self.active_bank_id, &self.active_page_id)?;
        let mut slots = BTreeMap::new();
        for slot_index in 0..page.slots_per_page {
            if let Some(binding) = page.bindings.get(&slot_index) {
                let context_ok = binding.supports_context(self.active_context);
                let action = binding.effective_action(modifiers);
                let toggled = match action {
                    EuconSoftkeyAction::Command { command_id, toggle } if *toggle => {
                        match self.toggle_states.get(command_id).copied() {
                            Some(val) => val,
                            None => false,
                        }
                    }
                    EuconSoftkeyAction::MomentaryContext { context } => {
                        *context == self.active_context
                    }
                    _ => false,
                };
                let available = self.online && binding.enabled && context_ok && !binding.locked;
                let led = if let Some(override_led) = self.led_overrides.get(&(
                    self.active_bank_id.clone(),
                    self.active_page_id.clone(),
                    slot_index,
                )) {
                    *override_led
                } else if !self.online || !binding.enabled || !context_ok {
                    binding.disabled_led
                } else if binding.locked {
                    EuconLedState {
                        color: EuconSoftkeyLedColor::Red,
                        pattern: EuconLedPattern::SlowBlink,
                        brightness: binding.disabled_led.brightness.max(35),
                    }
                } else if toggled {
                    binding.active_led
                } else {
                    binding.idle_led
                };
                slots.insert(
                    slot_index,
                    EuconLedSlotSnapshot {
                        slot_index,
                        key_id: binding.key_id.clone(),
                        display_label: binding.short_label.clone(),
                        led,
                        available,
                        toggled,
                        locked: binding.locked,
                    },
                );
            } else {
                slots.insert(
                    slot_index,
                    EuconLedSlotSnapshot {
                        slot_index,
                        key_id: String::new(),
                        display_label: String::new(),
                        led: EuconLedState::off(),
                        available: false,
                        toggled: false,
                        locked: false,
                    },
                );
            }
        }
        Ok(EuconLedFrame {
            surface_id: self.surface_id.clone(),
            bank_id: self.active_bank_id.clone(),
            page_id: self.active_page_id.clone(),
            context: self.active_context,
            slots,
        })
    }

    pub fn validate_all(&self) -> Result<(), EuconSoftkeySpecError> {
        validate_id(&self.surface_id)?;
        self.profile.validate()?;
        if self.banks.is_empty() {
            return Err(EuconSoftkeySpecError::EmptyBankSet);
        }
        for spec in self.macros.values() {
            spec.validate()?;
        }
        for (context, (bank_id, page_id)) in &self.context_auto_page {
            let bank = self.banks.get(bank_id).ok_or_else(|| {
                EuconSoftkeySpecError::NoMatchingContextBinding(format!(
                    "{}->{}",
                    context.label(),
                    bank_id
                ))
            })?;
            if !bank.pages.contains_key(page_id) {
                return Err(EuconSoftkeySpecError::UnknownPage {
                    bank_id: bank_id.clone(),
                    page_id: page_id.clone(),
                });
            }
        }
        for bank in self.banks.values() {
            bank.validate()?;
            for page in bank.pages.values() {
                for binding in page.bindings.values() {
                    self.validate_action_target(&bank.bank_id, &binding.action)?;
                    if let Some(shift_action) = &binding.shift_action {
                        self.validate_action_target(&bank.bank_id, shift_action)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_action_target(
        &self,
        owner_bank_id: &str,
        action: &EuconSoftkeyAction,
    ) -> Result<(), EuconSoftkeySpecError> {
        match action {
            EuconSoftkeyAction::Macro { macro_id } => {
                if !self.macros.contains_key(macro_id) {
                    return Err(EuconSoftkeySpecError::UnknownMacro(macro_id.clone()));
                }
            }
            EuconSoftkeyAction::SwitchPage { page_id } => {
                let bank = self
                    .banks
                    .get(owner_bank_id)
                    .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(owner_bank_id.to_string()))?;
                if !bank.pages.contains_key(page_id) {
                    return Err(EuconSoftkeySpecError::UnknownPage {
                        bank_id: owner_bank_id.to_string(),
                        page_id: page_id.clone(),
                    });
                }
            }
            EuconSoftkeyAction::SwitchBank {
                bank_id,
                initial_page_id,
            } => {
                let target_bank = self
                    .banks
                    .get(bank_id)
                    .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(bank_id.clone()))?;
                if let Some(page_id) = initial_page_id
                    && !target_bank.pages.contains_key(page_id)
                {
                    return Err(EuconSoftkeySpecError::UnknownPage {
                        bank_id: bank_id.clone(),
                        page_id: page_id.clone(),
                    });
                }
            }
            EuconSoftkeyAction::NoOp
            | EuconSoftkeyAction::Command { .. }
            | EuconSoftkeyAction::MomentaryContext { .. }
            | EuconSoftkeyAction::ToggleLock => {}
        }
        Ok(())
    }

    fn get_page(
        &self,
        bank_id: &str,
        page_id: &str,
    ) -> Result<&EuconSoftkeyPage, EuconSoftkeySpecError> {
        let bank = self
            .banks
            .get(bank_id)
            .ok_or_else(|| EuconSoftkeySpecError::UnknownBank(bank_id.to_string()))?;
        bank.pages
            .get(page_id)
            .ok_or_else(|| EuconSoftkeySpecError::UnknownPage {
                bank_id: bank_id.to_string(),
                page_id: page_id.to_string(),
            })
    }

    fn push_history(&mut self, bank_id: String, page_id: String, context: EuconFocusContext) {
        if self.history.len() >= MAX_HISTORY_LEN {
            self.history.remove(0);
        }
        self.history.push(EuconNavigationEntry {
            bank_id,
            page_id,
            context,
        });
    }

    fn record_audit(
        &mut self,
        bank_id: String,
        page_id: String,
        slot_index: usize,
        context: EuconFocusContext,
        modifiers: EuconModifierState,
        outcome_summary: &str,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_LEN {
            self.audit_log.remove(0);
        }
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.audit_log.push(EuconDispatchAuditRecord {
            sequence,
            bank_id,
            page_id,
            slot_index,
            context,
            modifiers,
            outcome_summary: outcome_summary.to_string(),
        });
    }
}

fn validate_id(value: &str) -> Result<(), EuconSoftkeySpecError> {
    if value.is_empty() || value.len() > MAX_ID_BYTES {
        return Err(EuconSoftkeySpecError::InvalidId(value.to_string()));
    }
    let valid = value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'));
    if !valid {
        return Err(EuconSoftkeySpecError::InvalidId(value.to_string()));
    }
    Ok(())
}

fn validate_label(value: &str) -> Result<(), EuconSoftkeySpecError> {
    if value.trim().is_empty() || value.len() > MAX_LABEL_BYTES {
        return Err(EuconSoftkeySpecError::InvalidLabel(value.to_string()));
    }
    Ok(())
}

fn validate_action(action: &EuconSoftkeyAction) -> Result<(), EuconSoftkeySpecError> {
    match action {
        EuconSoftkeyAction::Command { command_id, .. } => validate_id(command_id),
        EuconSoftkeyAction::Macro { macro_id } => validate_id(macro_id),
        EuconSoftkeyAction::SwitchPage { page_id } => validate_id(page_id),
        EuconSoftkeyAction::SwitchBank {
            bank_id,
            initial_page_id,
        } => {
            validate_id(bank_id)?;
            if let Some(page_id) = initial_page_id {
                validate_id(page_id)?;
            }
            Ok(())
        }
        EuconSoftkeyAction::NoOp
        | EuconSoftkeyAction::MomentaryContext { .. }
        | EuconSoftkeyAction::ToggleLock => Ok(()),
    }
}

#[cfg(test)]
mod tests;
