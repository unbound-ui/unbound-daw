use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuconSoftkeyError {
    InvalidProfile(String),
    EmptyIdentifier(String),
    DuplicateBank(String),
    BankNotFound(String),
    PageOutOfRange {
        bank_id: String,
        page_index: u16,
        max_pages: u16,
    },
    PageNotFound {
        bank_id: String,
        page_index: u16,
    },
    SlotOutOfRange {
        bank_id: String,
        slot: u16,
        keys_per_page: u16,
    },
    UnsupportedLayer {
        layer: ModifierLayer,
    },
    SlotLocked {
        bank_id: String,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
    },
    BankLocked {
        bank_id: String,
    },
    BindingNotFound {
        bank_id: String,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
    },
    BindingDisabled {
        bank_id: String,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
    },
    InvalidBinding(String),
    NoActiveBank,
    SurfaceOffline,
    SyncQueueFull {
        capacity: usize,
    },
    SyncConflictRejected {
        bank_id: String,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
        host_revision: u64,
        surface_revision: u64,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl EuconSoftkeyError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidProfile(reason) => format!("无效的控台配置档案：{reason}"),
            Self::EmptyIdentifier(field) => format!("标识符字段不能为空：{field}"),
            Self::DuplicateBank(id) => format!("软键库已存在：{id}"),
            Self::BankNotFound(id) => format!("未找到软键库：{id}"),
            Self::PageOutOfRange {
                bank_id,
                page_index,
                max_pages,
            } => format!("软键库 {bank_id} 的页码 {page_index} 超出上限（最大页数 {max_pages}）"),
            Self::PageNotFound {
                bank_id,
                page_index,
            } => format!("软键库 {bank_id} 中不存在页码 {page_index}"),
            Self::SlotOutOfRange {
                bank_id,
                slot,
                keys_per_page,
            } => format!("软键库 {bank_id} 的槽位 {slot} 超出每页容量（{keys_per_page}）"),
            Self::UnsupportedLayer { layer } => {
                format!("当前控台不支持修饰键层：{}", layer.label_zh())
            }
            Self::SlotLocked {
                bank_id,
                page_index,
                layer,
                slot,
            } => format!(
                "软键槽位已锁定，拒绝修改：{bank_id}/第{page_index}页/{}/槽位{slot}",
                layer.label_zh()
            ),
            Self::BankLocked { bank_id } => format!("软键库已锁定，拒绝修改：{bank_id}"),
            Self::BindingNotFound {
                bank_id,
                page_index,
                layer,
                slot,
            } => format!(
                "未找到软键绑定：{bank_id}/第{page_index}页/{}/槽位{slot}",
                layer.label_zh()
            ),
            Self::BindingDisabled {
                bank_id,
                page_index,
                layer,
                slot,
            } => format!(
                "软键绑定已禁用，无法触发：{bank_id}/第{page_index}页/{}/槽位{slot}",
                layer.label_zh()
            ),
            Self::InvalidBinding(reason) => format!("无效的软键绑定定义：{reason}"),
            Self::NoActiveBank => "当前没有激活的软键库".to_string(),
            Self::SurfaceOffline => "EUCON 控台当前处于离线状态".to_string(),
            Self::SyncQueueFull { capacity } => format!("同步增量队列已满（容量 {capacity}）"),
            Self::SyncConflictRejected {
                bank_id,
                page_index,
                layer,
                slot,
                host_revision,
                surface_revision,
            } => format!(
                "状态同步发生冲突并已拒绝：{bank_id}/第{page_index}页/{}/槽位{slot}（宿主版本 {host_revision}，控台版本 {surface_revision}）",
                layer.label_zh()
            ),
            Self::ChecksumMismatch { expected, actual } => {
                format!("页面快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for EuconSoftkeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for EuconSoftkeyError {}

pub type EuconResult<T> = Result<T, EuconSoftkeyError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurfaceModel {
    ArtistControl,
    AvidDock,
    AvidS1,
    AvidS3,
    AvidS4,
    AvidS6,
    Custom,
}

impl SurfaceModel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ArtistControl => "Artist Control",
            Self::AvidDock => "Avid Dock",
            Self::AvidS1 => "Avid S1",
            Self::AvidS3 => "Avid S3",
            Self::AvidS4 => "Avid S4",
            Self::AvidS6 => "Avid S6",
            Self::Custom => "自定义控台",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModifierLayer {
    Primary,
    Shift,
    Control,
    Alt,
    ShiftAlt,
}

impl ModifierLayer {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Primary => "主层",
            Self::Shift => "Shift层",
            Self::Control => "Control层",
            Self::Alt => "Alt层",
            Self::ShiftAlt => "Shift+Alt层",
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Primary => 0,
            Self::Shift => 1,
            Self::Control => 2,
            Self::Alt => 3,
            Self::ShiftAlt => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoftkeyActionKind {
    Momentary,
    Toggle,
    Latch,
    RadioGroup,
    PageJump,
    BankCycle,
    MacroSequence,
    NoOp,
}

impl SoftkeyActionKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Momentary => "瞬时触发",
            Self::Toggle => "翻转开关",
            Self::Latch => "自锁保持",
            Self::RadioGroup => "互斥单选组",
            Self::PageJump => "页码跳转",
            Self::BankCycle => "软键库轮切",
            Self::MacroSequence => "宏指令序列",
            Self::NoOp => "空操作",
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Momentary => 0,
            Self::Toggle => 1,
            Self::Latch => 2,
            Self::RadioGroup => 3,
            Self::PageJump => 4,
            Self::BankCycle => 5,
            Self::MacroSequence => 6,
            Self::NoOp => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoftkeyLedState {
    Off,
    Dim,
    Solid,
    SlowBlink,
    FastBlink,
    Pulse,
}

impl SoftkeyLedState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "熄灭",
            Self::Dim => "微亮",
            Self::Solid => "常亮",
            Self::SlowBlink => "慢闪",
            Self::FastBlink => "快闪",
            Self::Pulse => "呼吸",
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Dim => 1,
            Self::Solid => 2,
            Self::SlowBlink => 3,
            Self::FastBlink => 4,
            Self::Pulse => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoftkeyColor {
    Neutral,
    Red,
    Amber,
    Yellow,
    Green,
    Cyan,
    Blue,
    Magenta,
    White,
}

impl SoftkeyColor {
    pub fn rgb(&self) -> (u8, u8, u8) {
        match self {
            Self::Neutral => (128, 128, 128),
            Self::Red => (220, 60, 60),
            Self::Amber => (235, 140, 40),
            Self::Yellow => (230, 210, 60),
            Self::Green => (60, 200, 95),
            Self::Cyan => (55, 195, 220),
            Self::Blue => (70, 125, 235),
            Self::Magenta => (205, 85, 215),
            Self::White => (242, 244, 248),
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Neutral => 0,
            Self::Red => 1,
            Self::Amber => 2,
            Self::Yellow => 3,
            Self::Green => 4,
            Self::Cyan => 5,
            Self::Blue => 6,
            Self::Magenta => 7,
            Self::White => 8,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Neutral => "中性灰",
            Self::Red => "红色",
            Self::Amber => "琥珀色",
            Self::Yellow => "黄色",
            Self::Green => "绿色",
            Self::Cyan => "青色",
            Self::Blue => "蓝色",
            Self::Magenta => "品红",
            Self::White => "白色",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PagingMode {
    WrapAround,
    Clamped,
    StickyLastNonEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncDirection {
    HostToSurface,
    SurfaceToHost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncState {
    InSync,
    PendingPush,
    Conflict,
    Offline,
    Degraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictStrategy {
    HostWins,
    SurfaceWins,
    LatestRevisionWins,
    RejectOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeySurfaceProfile {
    pub model: SurfaceModel,
    pub display_name: String,
    pub keys_per_page: u16,
    pub max_pages_per_bank: u16,
    pub max_banks: u16,
    pub label_max_chars: usize,
    pub supports_rgb: bool,
    pub supported_layers: BTreeSet<ModifierLayer>,
}

impl SoftkeySurfaceProfile {
    pub fn preset(model: SurfaceModel) -> Self {
        let mut layers = BTreeSet::new();
        layers.insert(ModifierLayer::Primary);
        match model {
            SurfaceModel::ArtistControl => {
                layers.insert(ModifierLayer::Shift);
                Self {
                    model,
                    display_name: "Artist Control 标准配置".to_string(),
                    keys_per_page: 12,
                    max_pages_per_bank: 16,
                    max_banks: 8,
                    label_max_chars: 10,
                    supports_rgb: false,
                    supported_layers: layers,
                }
            }
            SurfaceModel::AvidDock => {
                layers.insert(ModifierLayer::Shift);
                layers.insert(ModifierLayer::Control);
                layers.insert(ModifierLayer::Alt);
                Self {
                    model,
                    display_name: "Avid Dock 软键配置".to_string(),
                    keys_per_page: 12,
                    max_pages_per_bank: 32,
                    max_banks: 12,
                    label_max_chars: 14,
                    supports_rgb: true,
                    supported_layers: layers,
                }
            }
            SurfaceModel::AvidS1 => {
                layers.insert(ModifierLayer::Shift);
                Self {
                    model,
                    display_name: "Avid S1 紧凑配置".to_string(),
                    keys_per_page: 8,
                    max_pages_per_bank: 24,
                    max_banks: 8,
                    label_max_chars: 12,
                    supports_rgb: true,
                    supported_layers: layers,
                }
            }
            SurfaceModel::AvidS3 => {
                layers.insert(ModifierLayer::Shift);
                layers.insert(ModifierLayer::Alt);
                Self {
                    model,
                    display_name: "Avid S3 桌面配置".to_string(),
                    keys_per_page: 8,
                    max_pages_per_bank: 24,
                    max_banks: 12,
                    label_max_chars: 12,
                    supports_rgb: true,
                    supported_layers: layers,
                }
            }
            SurfaceModel::AvidS4 => {
                layers.insert(ModifierLayer::Shift);
                layers.insert(ModifierLayer::Control);
                layers.insert(ModifierLayer::Alt);
                Self {
                    model,
                    display_name: "Avid S4 混音台配置".to_string(),
                    keys_per_page: 16,
                    max_pages_per_bank: 48,
                    max_banks: 16,
                    label_max_chars: 16,
                    supports_rgb: true,
                    supported_layers: layers,
                }
            }
            SurfaceModel::AvidS6 | SurfaceModel::Custom => {
                layers.insert(ModifierLayer::Shift);
                layers.insert(ModifierLayer::Control);
                layers.insert(ModifierLayer::Alt);
                layers.insert(ModifierLayer::ShiftAlt);
                Self {
                    model,
                    display_name: match model {
                        SurfaceModel::AvidS6 => "Avid S6 旗舰配置".to_string(),
                        _ => "自定义控台配置".to_string(),
                    },
                    keys_per_page: 16,
                    max_pages_per_bank: 64,
                    max_banks: 24,
                    label_max_chars: 16,
                    supports_rgb: true,
                    supported_layers: layers,
                }
            }
        }
    }

    pub fn validate(&self) -> EuconResult<()> {
        if self.display_name.trim().is_empty() {
            return Err(EuconSoftkeyError::EmptyIdentifier(
                "display_name".to_string(),
            ));
        }
        if self.keys_per_page == 0 {
            return Err(EuconSoftkeyError::InvalidProfile(
                "每页软键数必须大于 0".to_string(),
            ));
        }
        if self.max_pages_per_bank == 0 {
            return Err(EuconSoftkeyError::InvalidProfile(
                "每个软键库最大页数必须大于 0".to_string(),
            ));
        }
        if self.max_banks == 0 {
            return Err(EuconSoftkeyError::InvalidProfile(
                "最大软键库数量必须大于 0".to_string(),
            ));
        }
        if self.label_max_chars == 0 {
            return Err(EuconSoftkeyError::InvalidProfile(
                "屏幕标签最大字符数必须大于 0".to_string(),
            ));
        }
        if !self.supported_layers.contains(&ModifierLayer::Primary) {
            return Err(EuconSoftkeyError::InvalidProfile(
                "支持的修饰键层必须包含主层".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyBinding {
    pub command_id: String,
    pub label: String,
    pub action_kind: SoftkeyActionKind,
    pub radio_group_id: Option<String>,
    pub target_page: Option<u16>,
    pub target_bank_id: Option<String>,
    pub macro_steps: Vec<String>,
    pub color: SoftkeyColor,
    pub idle_led: SoftkeyLedState,
    pub active_led: SoftkeyLedState,
    pub enabled: bool,
    pub locked: bool,
    pub revision: u64,
}

impl SoftkeyBinding {
    pub fn new(
        command_id: impl Into<String>,
        label: impl Into<String>,
        action_kind: SoftkeyActionKind,
    ) -> Self {
        Self {
            command_id: command_id.into(),
            label: label.into(),
            action_kind,
            radio_group_id: None,
            target_page: None,
            target_bank_id: None,
            macro_steps: Vec::new(),
            color: SoftkeyColor::Blue,
            idle_led: SoftkeyLedState::Dim,
            active_led: SoftkeyLedState::Solid,
            enabled: true,
            locked: false,
            revision: 1,
        }
    }

    pub fn validate(&self) -> EuconResult<()> {
        if self.command_id.trim().is_empty() {
            return Err(EuconSoftkeyError::EmptyIdentifier("command_id".to_string()));
        }
        if self.label.trim().is_empty() {
            return Err(EuconSoftkeyError::EmptyIdentifier("label".to_string()));
        }
        if self.action_kind == SoftkeyActionKind::RadioGroup
            && self
                .radio_group_id
                .as_ref()
                .is_none_or(|g| g.trim().is_empty())
        {
            return Err(EuconSoftkeyError::InvalidBinding(
                "互斥单选组按键必须指定 radio_group_id".to_string(),
            ));
        }
        if self.action_kind == SoftkeyActionKind::PageJump && self.target_page.is_none() {
            return Err(EuconSoftkeyError::InvalidBinding(
                "页码跳转按键必须指定 target_page".to_string(),
            ));
        }
        if self.action_kind == SoftkeyActionKind::MacroSequence && self.macro_steps.is_empty() {
            return Err(EuconSoftkeyError::InvalidBinding(
                "宏指令序列按键至少包含一个步骤".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyPage {
    pub page_index: u16,
    pub title: String,
    pub bindings: BTreeMap<(ModifierLayer, u16), SoftkeyBinding>,
    pub pinned_slots: BTreeSet<u16>,
}

impl SoftkeyPage {
    pub fn new(page_index: u16, title: impl Into<String>) -> Self {
        Self {
            page_index,
            title: title.into(),
            bindings: BTreeMap::new(),
            pinned_slots: BTreeSet::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyBank {
    pub bank_id: String,
    pub display_name: String,
    pub category: String,
    pub pages: BTreeMap<u16, SoftkeyPage>,
    pub active_page: u16,
    pub active_layer: ModifierLayer,
    pub paging_mode: PagingMode,
    pub locked: bool,
    pub revision: u64,
}

impl SoftkeyBank {
    pub fn new(
        bank_id: impl Into<String>,
        display_name: impl Into<String>,
        category: impl Into<String>,
    ) -> Self {
        let mut pages = BTreeMap::new();
        pages.insert(0, SoftkeyPage::new(0, "第 1 页"));
        Self {
            bank_id: bank_id.into(),
            display_name: display_name.into(),
            category: category.into(),
            pages,
            active_page: 0,
            active_layer: ModifierLayer::Primary,
            paging_mode: PagingMode::WrapAround,
            locked: false,
            revision: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyDisplayCell {
    pub slot: u16,
    pub label: String,
    pub color: SoftkeyColor,
    pub rgb: (u8, u8, u8),
    pub led_state: SoftkeyLedState,
    pub active: bool,
    pub enabled: bool,
    pub locked: bool,
    pub action_kind: SoftkeyActionKind,
    pub command_id: Option<String>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRenderSnapshot {
    pub bank_id: String,
    pub page_index: u16,
    pub layer: ModifierLayer,
    pub cells: Vec<SoftkeyDisplayCell>,
    pub host_revision: u64,
    pub checksum: u64,
}

impl PageRenderSnapshot {
    pub fn verify_checksum(&self) -> EuconResult<()> {
        let actual = compute_snapshot_checksum(
            &self.bank_id,
            self.page_index,
            self.layer,
            self.host_revision,
            &self.cells,
        );
        if actual != self.checksum {
            return Err(EuconSoftkeyError::ChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceKeyPressEvent {
    pub surface_id: String,
    pub bank_id: String,
    pub page_index: u16,
    pub layer: ModifierLayer,
    pub slot: u16,
    pub pressed: bool,
    pub surface_revision: u64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEventOutcome {
    pub executed_commands: Vec<String>,
    pub active_state_changed: bool,
    pub new_active_state: bool,
    pub navigated_bank_id: Option<String>,
    pub navigated_page: Option<u16>,
    pub cleared_radio_slots: Vec<u16>,
    pub host_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDelta {
    pub bank_id: String,
    pub page_index: u16,
    pub layer: ModifierLayer,
    pub slot: u16,
    pub direction: SyncDirection,
    pub previous_active: bool,
    pub next_active: bool,
    pub host_revision: u64,
    pub surface_revision: u64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncConflict {
    pub bank_id: String,
    pub page_index: u16,
    pub layer: ModifierLayer,
    pub slot: u16,
    pub host_revision: u64,
    pub surface_revision: u64,
    pub resolution_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncBatchReport {
    pub state: SyncState,
    pub pushed_count: usize,
    pub applied_count: usize,
    pub skipped_count: usize,
    pub conflicts: Vec<SyncConflict>,
    pub checksum: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankAuditIssue {
    pub severity: AuditSeverity,
    pub bank_id: String,
    pub page_index: Option<u16>,
    pub slot: Option<u16>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankAuditReport {
    pub total_banks: usize,
    pub total_pages: usize,
    pub total_bindings: usize,
    pub issues: Vec<BankAuditIssue>,
    pub score_bps: u16,
    pub checksum: u64,
    pub summary_zh: String,
}

type SlotKey = (String, u16, ModifierLayer, u16);

#[derive(Debug, Clone)]
pub struct EuconSoftkeyPager {
    profile: SoftkeySurfaceProfile,
    banks: BTreeMap<String, SoftkeyBank>,
    bank_order: Vec<String>,
    active_bank_id: Option<String>,
    runtime_active: BTreeMap<SlotKey, bool>,
    radio_selection: BTreeMap<(String, String), (u16, ModifierLayer, u16)>,
    surface_mirror: BTreeMap<SlotKey, (bool, u64)>,
    pending_deltas: Vec<SyncDelta>,
    audit_log: Vec<String>,
    host_revision: u64,
    conflict_strategy: ConflictStrategy,
    max_pending_deltas: usize,
    max_audit_entries: usize,
    connected: bool,
}

impl EuconSoftkeyPager {
    pub fn new(profile: SoftkeySurfaceProfile) -> EuconResult<Self> {
        profile.validate()?;
        Ok(Self {
            profile,
            banks: BTreeMap::new(),
            bank_order: Vec::new(),
            active_bank_id: None,
            runtime_active: BTreeMap::new(),
            radio_selection: BTreeMap::new(),
            surface_mirror: BTreeMap::new(),
            pending_deltas: Vec::new(),
            audit_log: Vec::new(),
            host_revision: 1,
            conflict_strategy: ConflictStrategy::LatestRevisionWins,
            max_pending_deltas: 512,
            max_audit_entries: 256,
            connected: true,
        })
    }

    pub fn profile(&self) -> &SoftkeySurfaceProfile {
        &self.profile
    }

    pub fn host_revision(&self) -> u64 {
        self.host_revision
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn set_connected(&mut self, connected: bool) {
        self.connected = connected;
        self.push_log(if connected {
            "EUCON 控台已恢复连接".to_string()
        } else {
            "EUCON 控台已进入离线状态".to_string()
        });
    }

    pub fn set_conflict_strategy(&mut self, strategy: ConflictStrategy) {
        self.conflict_strategy = strategy;
    }

    pub fn set_max_pending_deltas(&mut self, capacity: usize) {
        self.max_pending_deltas = capacity.max(1);
    }

    pub fn pending_deltas(&self) -> &[SyncDelta] {
        &self.pending_deltas
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn active_bank_id(&self) -> Option<&str> {
        self.active_bank_id.as_deref()
    }

    pub fn bank(&self, bank_id: &str) -> Option<&SoftkeyBank> {
        self.banks.get(bank_id)
    }

    pub fn bank_count(&self) -> usize {
        self.banks.len()
    }

    pub fn sync_state(&self) -> SyncState {
        if !self.connected {
            return SyncState::Offline;
        }
        if !self.pending_deltas.is_empty() {
            return SyncState::PendingPush;
        }
        for (key, host_state) in &self.runtime_active {
            if let Some((surf_state, _)) = self.surface_mirror.get(key)
                && surf_state != host_state
            {
                return SyncState::Conflict;
            }
        }
        SyncState::InSync
    }

    pub fn register_bank(&mut self, bank: SoftkeyBank) -> EuconResult<()> {
        if bank.bank_id.trim().is_empty() {
            return Err(EuconSoftkeyError::EmptyIdentifier("bank_id".to_string()));
        }
        if bank.display_name.trim().is_empty() {
            return Err(EuconSoftkeyError::EmptyIdentifier(
                "display_name".to_string(),
            ));
        }
        if self.banks.contains_key(&bank.bank_id) {
            return Err(EuconSoftkeyError::DuplicateBank(bank.bank_id));
        }
        if self.banks.len() >= self.profile.max_banks as usize {
            return Err(EuconSoftkeyError::InvalidProfile(format!(
                "软键库数量已达控台上限：{}",
                self.profile.max_banks
            )));
        }
        if !self.profile.supported_layers.contains(&bank.active_layer) {
            return Err(EuconSoftkeyError::UnsupportedLayer {
                layer: bank.active_layer,
            });
        }
        for (page_idx, page) in &bank.pages {
            if *page_idx >= self.profile.max_pages_per_bank {
                return Err(EuconSoftkeyError::PageOutOfRange {
                    bank_id: bank.bank_id,
                    page_index: *page_idx,
                    max_pages: self.profile.max_pages_per_bank,
                });
            }
            for ((layer, slot), binding) in &page.bindings {
                if !self.profile.supported_layers.contains(layer) {
                    return Err(EuconSoftkeyError::UnsupportedLayer { layer: *layer });
                }
                if *slot >= self.profile.keys_per_page {
                    return Err(EuconSoftkeyError::SlotOutOfRange {
                        bank_id: bank.bank_id,
                        slot: *slot,
                        keys_per_page: self.profile.keys_per_page,
                    });
                }
                binding.validate()?;
            }
        }
        let id = bank.bank_id.clone();
        self.banks.insert(id.clone(), bank);
        self.bank_order.push(id.clone());
        if self.active_bank_id.is_none() {
            self.active_bank_id = Some(id.clone());
        }
        self.bump_revision();
        self.push_log(format!("已注册软键库：{id}"));
        Ok(())
    }

    pub fn remove_bank(&mut self, bank_id: &str) -> EuconResult<SoftkeyBank> {
        let Some(existing) = self.banks.get(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        if existing.locked {
            return Err(EuconSoftkeyError::BankLocked {
                bank_id: bank_id.to_string(),
            });
        }
        let Some(removed) = self.banks.remove(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        self.bank_order.retain(|id| id != bank_id);
        self.runtime_active.retain(|(b, _, _, _), _| b != bank_id);
        self.surface_mirror.retain(|(b, _, _, _), _| b != bank_id);
        self.radio_selection.retain(|(b, _), _| b != bank_id);
        self.pending_deltas.retain(|d| d.bank_id != bank_id);
        if self.active_bank_id.as_deref() == Some(bank_id) {
            self.active_bank_id = self.bank_order.first().cloned();
        }
        self.bump_revision();
        self.push_log(format!("已移除软键库：{bank_id}"));
        Ok(removed)
    }

    pub fn select_bank(&mut self, bank_id: &str) -> EuconResult<()> {
        if !self.banks.contains_key(bank_id) {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        }
        self.active_bank_id = Some(bank_id.to_string());
        self.bump_revision();
        self.push_log(format!("已切换当前软键库：{bank_id}"));
        Ok(())
    }

    pub fn cycle_bank(&mut self, forward: bool) -> EuconResult<String> {
        if self.bank_order.is_empty() {
            return Err(EuconSoftkeyError::NoActiveBank);
        }
        let current_idx = self
            .active_bank_id
            .as_deref()
            .and_then(|cur| self.bank_order.iter().position(|id| id == cur))
            .unwrap_or(0);
        let len = self.bank_order.len();
        let next_idx = if forward {
            (current_idx + 1) % len
        } else if current_idx == 0 {
            len - 1
        } else {
            current_idx - 1
        };
        let next_id = self.bank_order[next_idx].clone();
        self.active_bank_id = Some(next_id.clone());
        self.bump_revision();
        Ok(next_id)
    }

    pub fn add_page(
        &mut self,
        bank_id: &str,
        page_index: u16,
        title: impl Into<String>,
    ) -> EuconResult<()> {
        if page_index >= self.profile.max_pages_per_bank {
            return Err(EuconSoftkeyError::PageOutOfRange {
                bank_id: bank_id.to_string(),
                page_index,
                max_pages: self.profile.max_pages_per_bank,
            });
        }
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        if bank.locked {
            return Err(EuconSoftkeyError::BankLocked {
                bank_id: bank_id.to_string(),
            });
        }
        bank.pages
            .entry(page_index)
            .or_insert_with(|| SoftkeyPage::new(page_index, title));
        bank.revision = bank.revision.saturating_add(1);
        self.bump_revision();
        Ok(())
    }

    pub fn bind_softkey(
        &mut self,
        bank_id: &str,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
        mut binding: SoftkeyBinding,
    ) -> EuconResult<()> {
        if !self.profile.supported_layers.contains(&layer) {
            return Err(EuconSoftkeyError::UnsupportedLayer { layer });
        }
        if slot >= self.profile.keys_per_page {
            return Err(EuconSoftkeyError::SlotOutOfRange {
                bank_id: bank_id.to_string(),
                slot,
                keys_per_page: self.profile.keys_per_page,
            });
        }
        binding.validate()?;
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        if bank.locked {
            return Err(EuconSoftkeyError::BankLocked {
                bank_id: bank_id.to_string(),
            });
        }
        let Some(page) = bank.pages.get_mut(&page_index) else {
            return Err(EuconSoftkeyError::PageNotFound {
                bank_id: bank_id.to_string(),
                page_index,
            });
        };
        if let Some(existing) = page.bindings.get(&(layer, slot))
            && existing.locked
        {
            return Err(EuconSoftkeyError::SlotLocked {
                bank_id: bank_id.to_string(),
                page_index,
                layer,
                slot,
            });
        }
        let next_rev = self.host_revision.saturating_add(1);
        binding.revision = next_rev;
        page.bindings.insert((layer, slot), binding);
        bank.revision = next_rev;
        self.host_revision = next_rev;
        let key = (bank_id.to_string(), page_index, layer, slot);
        self.runtime_active.entry(key).or_insert(false);
        self.record_delta(
            bank_id,
            page_index,
            layer,
            slot,
            SyncDirection::HostToSurface,
            false,
            false,
            next_rev,
            0,
        )?;
        Ok(())
    }

    pub fn unbind_softkey(
        &mut self,
        bank_id: &str,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
    ) -> EuconResult<SoftkeyBinding> {
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        if bank.locked {
            return Err(EuconSoftkeyError::BankLocked {
                bank_id: bank_id.to_string(),
            });
        }
        let Some(page) = bank.pages.get_mut(&page_index) else {
            return Err(EuconSoftkeyError::PageNotFound {
                bank_id: bank_id.to_string(),
                page_index,
            });
        };
        if let Some(existing) = page.bindings.get(&(layer, slot))
            && existing.locked
        {
            return Err(EuconSoftkeyError::SlotLocked {
                bank_id: bank_id.to_string(),
                page_index,
                layer,
                slot,
            });
        }
        let Some(removed) = page.bindings.remove(&(layer, slot)) else {
            return Err(EuconSoftkeyError::BindingNotFound {
                bank_id: bank_id.to_string(),
                page_index,
                layer,
                slot,
            });
        };
        bank.revision = bank.revision.saturating_add(1);
        let key = (bank_id.to_string(), page_index, layer, slot);
        self.runtime_active.remove(&key);
        self.surface_mirror.remove(&key);
        self.bump_revision();
        Ok(removed)
    }

    pub fn set_slot_locked(
        &mut self,
        bank_id: &str,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
        locked: bool,
    ) -> EuconResult<()> {
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        let Some(page) = bank.pages.get_mut(&page_index) else {
            return Err(EuconSoftkeyError::PageNotFound {
                bank_id: bank_id.to_string(),
                page_index,
            });
        };
        let Some(binding) = page.bindings.get_mut(&(layer, slot)) else {
            return Err(EuconSoftkeyError::BindingNotFound {
                bank_id: bank_id.to_string(),
                page_index,
                layer,
                slot,
            });
        };
        binding.locked = locked;
        self.bump_revision();
        Ok(())
    }

    pub fn set_bank_locked(&mut self, bank_id: &str, locked: bool) -> EuconResult<()> {
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        bank.locked = locked;
        self.bump_revision();
        Ok(())
    }

    pub fn set_layer(&mut self, bank_id: &str, layer: ModifierLayer) -> EuconResult<()> {
        if !self.profile.supported_layers.contains(&layer) {
            return Err(EuconSoftkeyError::UnsupportedLayer { layer });
        }
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        bank.active_layer = layer;
        bank.revision = bank.revision.saturating_add(1);
        self.bump_revision();
        Ok(())
    }

    pub fn jump_to_page(&mut self, bank_id: &str, page_index: u16) -> EuconResult<u16> {
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        if !bank.pages.contains_key(&page_index) {
            return Err(EuconSoftkeyError::PageNotFound {
                bank_id: bank_id.to_string(),
                page_index,
            });
        }
        bank.active_page = page_index;
        bank.revision = bank.revision.saturating_add(1);
        self.bump_revision();
        Ok(page_index)
    }

    pub fn step_page(&mut self, bank_id: &str, delta: i32) -> EuconResult<u16> {
        let Some(bank) = self.banks.get_mut(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        let keys: Vec<u16> = bank
            .pages
            .iter()
            .filter_map(|(idx, page)| match bank.paging_mode {
                PagingMode::StickyLastNonEmpty if page.is_empty() => None,
                _ => Some(*idx),
            })
            .collect();
        if keys.is_empty() {
            return Ok(bank.active_page);
        }
        let current_pos = keys
            .iter()
            .position(|p| *p == bank.active_page)
            .unwrap_or(0) as i64;
        let len = keys.len() as i64;
        let raw_target = current_pos + delta as i64;
        let target_pos = match bank.paging_mode {
            PagingMode::WrapAround => ((raw_target % len) + len) % len,
            PagingMode::Clamped | PagingMode::StickyLastNonEmpty => raw_target.clamp(0, len - 1),
        } as usize;
        let next_page = keys[target_pos];
        bank.active_page = next_page;
        bank.revision = bank.revision.saturating_add(1);
        self.bump_revision();
        Ok(next_page)
    }

    pub fn handle_key_event(
        &mut self,
        event: &SurfaceKeyPressEvent,
    ) -> EuconResult<KeyEventOutcome> {
        if !self.connected {
            return Err(EuconSoftkeyError::SurfaceOffline);
        }
        if !self.profile.supported_layers.contains(&event.layer) {
            return Err(EuconSoftkeyError::UnsupportedLayer { layer: event.layer });
        }
        if event.slot >= self.profile.keys_per_page {
            return Err(EuconSoftkeyError::SlotOutOfRange {
                bank_id: event.bank_id.clone(),
                slot: event.slot,
                keys_per_page: self.profile.keys_per_page,
            });
        }

        let binding = {
            let Some(bank) = self.banks.get(&event.bank_id) else {
                return Err(EuconSoftkeyError::BankNotFound(event.bank_id.clone()));
            };
            let Some(page) = bank.pages.get(&event.page_index) else {
                return Err(EuconSoftkeyError::PageNotFound {
                    bank_id: event.bank_id.clone(),
                    page_index: event.page_index,
                });
            };
            let Some(b) = page.bindings.get(&(event.layer, event.slot)) else {
                return Err(EuconSoftkeyError::BindingNotFound {
                    bank_id: event.bank_id.clone(),
                    page_index: event.page_index,
                    layer: event.layer,
                    slot: event.slot,
                });
            };
            b.clone()
        };

        if !binding.enabled {
            return Err(EuconSoftkeyError::BindingDisabled {
                bank_id: event.bank_id.clone(),
                page_index: event.page_index,
                layer: event.layer,
                slot: event.slot,
            });
        }

        let key: SlotKey = (
            event.bank_id.clone(),
            event.page_index,
            event.layer,
            event.slot,
        );
        let prev_active = self.runtime_active.get(&key).copied().unwrap_or(false);
        let mut next_active = prev_active;
        let mut executed_commands = Vec::new();
        let mut navigated_bank_id = None;
        let mut navigated_page = None;
        let mut cleared_radio_slots = Vec::new();

        match binding.action_kind {
            SoftkeyActionKind::Momentary => {
                next_active = event.pressed;
                if event.pressed {
                    executed_commands.push(binding.command_id.clone());
                }
            }
            SoftkeyActionKind::Toggle => {
                if event.pressed {
                    next_active = !prev_active;
                    executed_commands.push(binding.command_id.clone());
                }
            }
            SoftkeyActionKind::Latch => {
                if event.pressed {
                    next_active = true;
                    executed_commands.push(binding.command_id.clone());
                }
            }
            SoftkeyActionKind::RadioGroup => {
                if event.pressed {
                    let group_id = binding.radio_group_id.clone().unwrap_or_default();
                    let group_key = (event.bank_id.clone(), group_id);
                    if let Some((old_page, old_layer, old_slot)) = self
                        .radio_selection
                        .insert(group_key, (event.page_index, event.layer, event.slot))
                        && (old_page, old_layer, old_slot)
                            != (event.page_index, event.layer, event.slot)
                    {
                        let old_key = (event.bank_id.clone(), old_page, old_layer, old_slot);
                        self.runtime_active.insert(old_key, false);
                        cleared_radio_slots.push(old_slot);
                    }
                    next_active = true;
                    executed_commands.push(binding.command_id.clone());
                }
            }
            SoftkeyActionKind::PageJump => {
                if event.pressed
                    && let Some(target_page) = binding.target_page
                {
                    let jumped = self.jump_to_page(&event.bank_id, target_page)?;
                    navigated_page = Some(jumped);
                    executed_commands.push(binding.command_id.clone());
                }
            }
            SoftkeyActionKind::BankCycle => {
                if event.pressed {
                    if let Some(target_bank) = &binding.target_bank_id {
                        self.select_bank(target_bank)?;
                        navigated_bank_id = Some(target_bank.clone());
                    } else {
                        let next_bank = self.cycle_bank(true)?;
                        navigated_bank_id = Some(next_bank);
                    }
                    executed_commands.push(binding.command_id.clone());
                }
            }
            SoftkeyActionKind::MacroSequence => {
                if event.pressed {
                    for step in &binding.macro_steps {
                        executed_commands.push(step.clone());
                    }
                }
            }
            SoftkeyActionKind::NoOp => {}
        }

        let changed = next_active != prev_active;
        self.runtime_active.insert(key.clone(), next_active);
        let next_rev = self.host_revision.saturating_add(1);
        self.host_revision = next_rev;
        self.surface_mirror
            .insert(key, (next_active, event.surface_revision.max(next_rev)));
        if changed {
            self.record_delta(
                &event.bank_id,
                event.page_index,
                event.layer,
                event.slot,
                SyncDirection::SurfaceToHost,
                prev_active,
                next_active,
                event.surface_revision,
                event.timestamp_ms,
            )?;
        }
        Ok(KeyEventOutcome {
            executed_commands,
            active_state_changed: changed,
            new_active_state: next_active,
            navigated_bank_id,
            navigated_page,
            cleared_radio_slots,
            host_revision: self.host_revision,
        })
    }

    pub fn render_active_page(&self) -> EuconResult<PageRenderSnapshot> {
        let Some(bank_id) = self.active_bank_id.as_deref() else {
            return Err(EuconSoftkeyError::NoActiveBank);
        };
        let Some(bank) = self.banks.get(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        self.render_page(bank_id, bank.active_page, bank.active_layer)
    }

    pub fn render_page(
        &self,
        bank_id: &str,
        page_index: u16,
        layer: ModifierLayer,
    ) -> EuconResult<PageRenderSnapshot> {
        if !self.profile.supported_layers.contains(&layer) {
            return Err(EuconSoftkeyError::UnsupportedLayer { layer });
        }
        let Some(bank) = self.banks.get(bank_id) else {
            return Err(EuconSoftkeyError::BankNotFound(bank_id.to_string()));
        };
        let Some(page) = bank.pages.get(&page_index) else {
            return Err(EuconSoftkeyError::PageNotFound {
                bank_id: bank_id.to_string(),
                page_index,
            });
        };
        let mut cells = Vec::with_capacity(self.profile.keys_per_page as usize);
        for slot in 0..self.profile.keys_per_page {
            if let Some(binding) = page.bindings.get(&(layer, slot)) {
                let key = (bank_id.to_string(), page_index, layer, slot);
                let active = self.runtime_active.get(&key).copied().unwrap_or(false);
                let led_state = if !binding.enabled {
                    SoftkeyLedState::Off
                } else if active {
                    binding.active_led
                } else {
                    binding.idle_led
                };
                let color = if self.profile.supports_rgb {
                    binding.color
                } else {
                    SoftkeyColor::White
                };
                let rgb = if !binding.enabled {
                    (24, 24, 24)
                } else {
                    color.rgb()
                };
                cells.push(SoftkeyDisplayCell {
                    slot,
                    label: truncate_chars(&binding.label, self.profile.label_max_chars),
                    color,
                    rgb,
                    led_state,
                    active,
                    enabled: binding.enabled,
                    locked: binding.locked,
                    action_kind: binding.action_kind,
                    command_id: Some(binding.command_id.clone()),
                    revision: binding.revision,
                });
            } else {
                cells.push(SoftkeyDisplayCell {
                    slot,
                    label: String::new(),
                    color: SoftkeyColor::Neutral,
                    rgb: (0, 0, 0),
                    led_state: SoftkeyLedState::Off,
                    active: false,
                    enabled: false,
                    locked: false,
                    action_kind: SoftkeyActionKind::NoOp,
                    command_id: None,
                    revision: 0,
                });
            }
        }
        let checksum =
            compute_snapshot_checksum(bank_id, page_index, layer, self.host_revision, &cells);
        Ok(PageRenderSnapshot {
            bank_id: bank_id.to_string(),
            page_index,
            layer,
            cells,
            host_revision: self.host_revision,
            checksum,
        })
    }

    pub fn reconcile_surface_state(
        &mut self,
        incoming: &[(String, u16, ModifierLayer, u16, bool, u64)],
        timestamp_ms: u64,
    ) -> EuconResult<SyncBatchReport> {
        if !self.connected {
            return Err(EuconSoftkeyError::SurfaceOffline);
        }
        let mut applied_count = 0usize;
        let mut skipped_count = 0usize;
        let mut conflicts = Vec::new();
        for (bank_id, page_index, layer, slot, surface_active, surface_rev) in incoming {
            if !self.banks.contains_key(bank_id) {
                skipped_count += 1;
                continue;
            }
            let key: SlotKey = (bank_id.clone(), *page_index, *layer, *slot);
            let host_active = self.runtime_active.get(&key).copied().unwrap_or(false);
            let host_rev = self.slot_revision(bank_id, *page_index, *layer, *slot);
            if host_active == *surface_active {
                self.surface_mirror
                    .insert(key, (*surface_active, *surface_rev));
                skipped_count += 1;
                continue;
            }
            let resolution_zh = match self.conflict_strategy {
                ConflictStrategy::HostWins => {
                    self.surface_mirror
                        .insert(key, (host_active, self.host_revision));
                    "宿主状态优先，已覆盖控台旧值".to_string()
                }
                ConflictStrategy::SurfaceWins => {
                    self.runtime_active.insert(key.clone(), *surface_active);
                    self.surface_mirror
                        .insert(key, (*surface_active, *surface_rev));
                    self.record_delta(
                        bank_id,
                        *page_index,
                        *layer,
                        *slot,
                        SyncDirection::SurfaceToHost,
                        host_active,
                        *surface_active,
                        *surface_rev,
                        timestamp_ms,
                    )?;
                    applied_count += 1;
                    "控台状态优先，已更新宿主状态".to_string()
                }
                ConflictStrategy::LatestRevisionWins => {
                    if *surface_rev >= host_rev {
                        self.runtime_active.insert(key.clone(), *surface_active);
                        self.surface_mirror
                            .insert(key, (*surface_active, *surface_rev));
                        applied_count += 1;
                        "按最新修订号合并，采用控台状态".to_string()
                    } else {
                        self.surface_mirror.insert(key, (host_active, host_rev));
                        "按最新修订号合并，保留宿主状态".to_string()
                    }
                }
                ConflictStrategy::RejectOnConflict => {
                    return Err(EuconSoftkeyError::SyncConflictRejected {
                        bank_id: bank_id.clone(),
                        page_index: *page_index,
                        layer: *layer,
                        slot: *slot,
                        host_revision: host_rev,
                        surface_revision: *surface_rev,
                    });
                }
            };
            conflicts.push(SyncConflict {
                bank_id: bank_id.clone(),
                page_index: *page_index,
                layer: *layer,
                slot: *slot,
                host_revision: host_rev,
                surface_revision: *surface_rev,
                resolution_zh,
            });
        }
        let pushed_count = self.pending_deltas.len();
        self.pending_deltas.clear();
        self.bump_revision();
        let checksum = self.compute_global_checksum();
        let state = if conflicts.is_empty() {
            SyncState::InSync
        } else {
            SyncState::Degraded
        };
        let summary_zh = format!(
            "同步对账完成：推送 {pushed_count} 项，采纳控台 {applied_count} 项，跳过 {skipped_count} 项，解决冲突 {} 项",
            conflicts.len()
        );
        self.push_log(summary_zh.clone());
        Ok(SyncBatchReport {
            state,
            pushed_count,
            applied_count,
            skipped_count,
            conflicts,
            checksum,
            summary_zh,
        })
    }

    pub fn audit_all_banks(&self) -> BankAuditReport {
        let mut issues = Vec::new();
        let mut total_pages = 0usize;
        let mut total_bindings = 0usize;
        let mut error_count = 0usize;
        let mut warn_count = 0usize;

        for (bank_id, bank) in &self.banks {
            let mut seen_commands: BTreeMap<String, (u16, ModifierLayer, u16)> = BTreeMap::new();
            total_pages += bank.pages.len();
            for (page_idx, page) in &bank.pages {
                if page.is_empty() {
                    warn_count += 1;
                    issues.push(BankAuditIssue {
                        severity: AuditSeverity::Warning,
                        bank_id: bank_id.clone(),
                        page_index: Some(*page_idx),
                        slot: None,
                        message_zh: format!("软键页 {page_idx} 当前为空页"),
                    });
                }
                for ((layer, slot), binding) in &page.bindings {
                    total_bindings += 1;
                    if binding.label.chars().count() > self.profile.label_max_chars {
                        warn_count += 1;
                        issues.push(BankAuditIssue {
                            severity: AuditSeverity::Warning,
                            bank_id: bank_id.clone(),
                            page_index: Some(*page_idx),
                            slot: Some(*slot),
                            message_zh: format!(
                                "软键标签超长将被截断：{}（上限 {} 字符）",
                                binding.label, self.profile.label_max_chars
                            ),
                        });
                    }
                    if binding.action_kind == SoftkeyActionKind::PageJump
                        && let Some(target_page) = binding.target_page
                        && !bank.pages.contains_key(&target_page)
                    {
                        error_count += 1;
                        issues.push(BankAuditIssue {
                            severity: AuditSeverity::Error,
                            bank_id: bank_id.clone(),
                            page_index: Some(*page_idx),
                            slot: Some(*slot),
                            message_zh: format!("页码跳转目标不存在：{target_page}"),
                        });
                    }
                    if binding.action_kind == SoftkeyActionKind::BankCycle
                        && let Some(target_bank) = &binding.target_bank_id
                        && !self.banks.contains_key(target_bank)
                    {
                        error_count += 1;
                        issues.push(BankAuditIssue {
                            severity: AuditSeverity::Error,
                            bank_id: bank_id.clone(),
                            page_index: Some(*page_idx),
                            slot: Some(*slot),
                            message_zh: format!("目标软键库不存在：{target_bank}"),
                        });
                    }
                    if let Some((prev_page, prev_layer, prev_slot)) =
                        seen_commands.get(&binding.command_id)
                        && (*prev_page, *prev_layer, *prev_slot) != (*page_idx, *layer, *slot)
                    {
                        issues.push(BankAuditIssue {
                            severity: AuditSeverity::Info,
                            bank_id: bank_id.clone(),
                            page_index: Some(*page_idx),
                            slot: Some(*slot),
                            message_zh: format!(
                                "命令 {} 与第{prev_page}页/{}/槽位{prev_slot} 重复映射",
                                binding.command_id,
                                prev_layer.label_zh()
                            ),
                        });
                    } else {
                        seen_commands
                            .insert(binding.command_id.clone(), (*page_idx, *layer, *slot));
                    }
                }
            }
        }

        let penalty = (error_count.saturating_mul(1500) + warn_count.saturating_mul(300)) as u16;
        let score_bps = 10_000u16.saturating_sub(penalty);
        let checksum = self.compute_global_checksum();
        let summary_zh = format!(
            "审计完成：{} 个软键库，{} 页，{} 个绑定，错误 {}，警告 {}，健康评分 {} bps",
            self.banks.len(),
            total_pages,
            total_bindings,
            error_count,
            warn_count,
            score_bps
        );

        BankAuditReport {
            total_banks: self.banks.len(),
            total_pages,
            total_bindings,
            issues,
            score_bps,
            checksum,
            summary_zh,
        }
    }

    pub fn compute_global_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_mix_u64(h, self.host_revision);
        h = fnv_mix_u16(h, self.profile.keys_per_page);
        for (bank_id, bank) in &self.banks {
            h = fnv_mix_str(h, bank_id);
            h = fnv_mix_u16(h, bank.active_page);
            h = fnv_mix_u8(h, bank.active_layer.code());
            for (page_idx, page) in &bank.pages {
                h = fnv_mix_u16(h, *page_idx);
                for ((layer, slot), binding) in &page.bindings {
                    h = fnv_mix_u8(h, layer.code());
                    h = fnv_mix_u16(h, *slot);
                    h = fnv_mix_str(h, &binding.command_id);
                    h = fnv_mix_u8(h, binding.action_kind.code());
                    h = fnv_mix_u8(h, binding.color.code());
                    h = fnv_mix_u8(h, u8::from(binding.enabled));
                    h = fnv_mix_u8(h, u8::from(binding.locked));
                    let key = (bank_id.clone(), *page_idx, *layer, *slot);
                    let active = self.runtime_active.get(&key).copied().unwrap_or(false);
                    h = fnv_mix_u8(h, u8::from(active));
                }
            }
        }
        h
    }

    fn slot_revision(
        &self,
        bank_id: &str,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
    ) -> u64 {
        self.banks
            .get(bank_id)
            .and_then(|b| b.pages.get(&page_index))
            .and_then(|p| p.bindings.get(&(layer, slot)))
            .map_or(self.host_revision, |binding| binding.revision)
    }

    fn bump_revision(&mut self) {
        self.host_revision = self.host_revision.saturating_add(1);
    }

    #[allow(clippy::too_many_arguments)]
    fn record_delta(
        &mut self,
        bank_id: &str,
        page_index: u16,
        layer: ModifierLayer,
        slot: u16,
        direction: SyncDirection,
        previous_active: bool,
        next_active: bool,
        surface_revision: u64,
        timestamp_ms: u64,
    ) -> EuconResult<()> {
        if self.pending_deltas.len() >= self.max_pending_deltas {
            return Err(EuconSoftkeyError::SyncQueueFull {
                capacity: self.max_pending_deltas,
            });
        }
        self.pending_deltas.push(SyncDelta {
            bank_id: bank_id.to_string(),
            page_index,
            layer,
            slot,
            direction,
            previous_active,
            next_active,
            host_revision: self.host_revision,
            surface_revision,
            timestamp_ms,
        });
        Ok(())
    }

    fn push_log(&mut self, msg: String) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(msg);
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

fn fnv_mix_u8(mut h: u64, v: u8) -> u64 {
    h ^= u64::from(v);
    h.wrapping_mul(FNV_PRIME)
}

fn fnv_mix_u16(h: u64, v: u16) -> u64 {
    let bytes = v.to_le_bytes();
    fnv_mix_u8(fnv_mix_u8(h, bytes[0]), bytes[1])
}

fn fnv_mix_u64(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h = fnv_mix_u8(h, b);
    }
    h
}

fn fnv_mix_str(mut h: u64, s: &str) -> u64 {
    for b in s.as_bytes() {
        h = fnv_mix_u8(h, *b);
    }
    fnv_mix_u8(h, 0xff)
}

fn compute_snapshot_checksum(
    bank_id: &str,
    page_index: u16,
    layer: ModifierLayer,
    host_revision: u64,
    cells: &[SoftkeyDisplayCell],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_mix_str(h, bank_id);
    h = fnv_mix_u16(h, page_index);
    h = fnv_mix_u8(h, layer.code());
    h = fnv_mix_u64(h, host_revision);
    for cell in cells {
        h = fnv_mix_u16(h, cell.slot);
        h = fnv_mix_str(h, &cell.label);
        h = fnv_mix_u8(h, cell.color.code());
        h = fnv_mix_u8(h, cell.led_state.code());
        h = fnv_mix_u8(h, u8::from(cell.active));
        h = fnv_mix_u8(h, u8::from(cell.enabled));
        h = fnv_mix_u8(h, u8::from(cell.locked));
        h = fnv_mix_u8(h, cell.action_kind.code());
        h = fnv_mix_u64(h, cell.revision);
    }
    h
}

#[cfg(test)]
mod tests;
