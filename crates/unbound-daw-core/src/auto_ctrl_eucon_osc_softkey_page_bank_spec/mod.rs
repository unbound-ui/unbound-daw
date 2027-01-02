#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoftkeyPageBankError {
    InvalidSurfaceModel(String),
    InvalidBankWidth(u16),
    InvalidPageDimensions {
        rows: u8,
        cols: u8,
    },
    PageNotFound(u32),
    DuplicatePageId(u32),
    EmptyPageName,
    PageLocked(u32),
    PageHistoryEmpty,
    SlotNotFound {
        page_id: u32,
        slot_id: u16,
    },
    DuplicateSlotId {
        page_id: u32,
        slot_id: u16,
    },
    SlotPositionConflict {
        page_id: u32,
        zone: SoftkeyZone,
        row: u8,
        col: u8,
        existing_slot_id: u16,
    },
    SlotOutOfBounds {
        page_id: u32,
        row: u8,
        col: u8,
        max_rows: u8,
        max_cols: u8,
    },
    SlotLocked {
        page_id: u32,
        slot_id: u16,
    },
    InheritanceCycle {
        page_id: u32,
        ancestor_id: u32,
    },
    ChannelNotFound(u64),
    DuplicateChannelId(u64),
    ChannelHidden(u64),
    StripIndexOutOfRange {
        strip_index: u16,
        bank_width: u16,
    },
    TooManyLockedStrips {
        locked: usize,
        bank_width: usize,
    },
    LockedStripConflict {
        strip_index: u16,
        existing_channel_id: u64,
    },
    InvalidThrottlePolicy(String),
    ConsoleNotFound(u32),
    DuplicateConsoleId(u32),
    ConsoleOffline(u32),
    InvalidSyncGroup(u32),
    InvalidOscAddress(String),
    InvalidEuConCommand(String),
    RadioGroupRequired {
        page_id: u32,
        slot_id: u16,
    },
    EmptySlotLabel {
        page_id: u32,
        slot_id: u16,
    },
    InvalidLongPressThreshold {
        threshold_ms: u32,
    },
}

impl fmt::Display for SoftkeyPageBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSurfaceModel(detail) => {
                write!(f, "无效的物理控台型号配置：{detail}")
            }
            Self::InvalidBankWidth(width) => {
                write!(f, "不支持的通道组宽度：{width}，仅支持 8、16、24 或 32")
            }
            Self::InvalidPageDimensions { rows, cols } => {
                write!(f, "无效的软键页网格尺寸：{rows} 行 × {cols} 列")
            }
            Self::PageNotFound(page_id) => {
                write!(f, "未找到软键页：{page_id}")
            }
            Self::DuplicatePageId(page_id) => {
                write!(f, "软键页编号重复：{page_id}")
            }
            Self::EmptyPageName => write!(f, "软键页名称不能为空"),
            Self::PageLocked(page_id) => {
                write!(f, "软键页已锁定，拒绝翻页或编辑：{page_id}")
            }
            Self::PageHistoryEmpty => write!(f, "软键页浏览历史为空，无法返回上一页"),
            Self::SlotNotFound { page_id, slot_id } => {
                write!(f, "软键页 {page_id} 中未找到槽位 {slot_id}")
            }
            Self::DuplicateSlotId { page_id, slot_id } => {
                write!(f, "软键页 {page_id} 中槽位编号重复：{slot_id}")
            }
            Self::SlotPositionConflict {
                page_id,
                zone,
                row,
                col,
                existing_slot_id,
            } => {
                write!(
                    f,
                    "软键页 {page_id} 区域 {} 坐标 ({row}, {col}) 已被槽位 {existing_slot_id} 占用",
                    zone.display_name()
                )
            }
            Self::SlotOutOfBounds {
                page_id,
                row,
                col,
                max_rows,
                max_cols,
            } => {
                write!(
                    f,
                    "软键页 {page_id} 槽位坐标 ({row}, {col}) 超出网格上限 ({max_rows}, {max_cols})"
                )
            }
            Self::SlotLocked { page_id, slot_id } => {
                write!(f, "软键页 {page_id} 的槽位 {slot_id} 已锁定，拒绝修改")
            }
            Self::InheritanceCycle {
                page_id,
                ancestor_id,
            } => {
                write!(
                    f,
                    "软键页 {page_id} 与祖先页 {ancestor_id} 之间存在继承循环"
                )
            }
            Self::ChannelNotFound(channel_id) => {
                write!(f, "未找到通道：{channel_id}")
            }
            Self::DuplicateChannelId(channel_id) => {
                write!(f, "通道编号重复：{channel_id}")
            }
            Self::ChannelHidden(channel_id) => {
                write!(f, "通道 {channel_id} 当前处于隐藏状态，无法锁定至条带")
            }
            Self::StripIndexOutOfRange {
                strip_index,
                bank_width,
            } => {
                write!(
                    f,
                    "物理条带索引 {strip_index} 超出当前通道组宽度 {bank_width}"
                )
            }
            Self::TooManyLockedStrips { locked, bank_width } => {
                write!(
                    f,
                    "锁定条带数量 {locked} 超出或占满通道组宽度 {bank_width}，无法执行翻页"
                )
            }
            Self::LockedStripConflict {
                strip_index,
                existing_channel_id,
            } => {
                write!(
                    f,
                    "物理条带 {strip_index} 已被通道 {existing_channel_id} 锁定"
                )
            }
            Self::InvalidThrottlePolicy(detail) => {
                write!(f, "反馈节流策略参数无效：{detail}")
            }
            Self::ConsoleNotFound(console_id) => {
                write!(f, "未找到控台实例：{console_id}")
            }
            Self::DuplicateConsoleId(console_id) => {
                write!(f, "控台实例编号重复：{console_id}")
            }
            Self::ConsoleOffline(console_id) => {
                write!(f, "控台实例 {console_id} 当前离线，无法执行操作")
            }
            Self::InvalidSyncGroup(group_id) => {
                write!(f, "无效的多控台同步组编号：{group_id}")
            }
            Self::InvalidOscAddress(addr) => {
                write!(f, "无效的 OSC 地址：{addr}（必须以 / 开头且不含空白字符）")
            }
            Self::InvalidEuConCommand(cmd) => {
                write!(f, "无效的 EuCon 命令标识：{cmd}")
            }
            Self::RadioGroupRequired { page_id, slot_id } => {
                write!(
                    f,
                    "软键页 {page_id} 槽位 {slot_id} 为单选组模式，必须指定 radio_group_id"
                )
            }
            Self::EmptySlotLabel { page_id, slot_id } => {
                write!(f, "软键页 {page_id} 槽位 {slot_id} 的显示标签不能为空")
            }
            Self::InvalidLongPressThreshold { threshold_ms } => {
                write!(
                    f,
                    "长按判定阈值 {threshold_ms} 毫秒无效，须位于 150..=5000 范围"
                )
            }
        }
    }
}

impl Error for SoftkeyPageBankError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConsoleProtocol {
    EuCon,
    OscUdp,
    OscTcp,
    HybridBridge,
}

impl ConsoleProtocol {
    pub fn mask_bit(self) -> u8 {
        match self {
            Self::EuCon => 0b0001,
            Self::OscUdp => 0b0010,
            Self::OscTcp => 0b0100,
            Self::HybridBridge => 0b1000,
        }
    }

    pub fn supports_eucon(self) -> bool {
        matches!(self, Self::EuCon | Self::HybridBridge)
    }

    pub fn supports_osc(self) -> bool {
        matches!(self, Self::OscUdp | Self::OscTcp | Self::HybridBridge)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::EuCon => "EuCon",
            Self::OscUdp => "OSC/UDP",
            Self::OscTcp => "OSC/TCP",
            Self::HybridBridge => "EuCon+OSC 混合桥接",
        }
    }

    pub fn all_mask() -> u8 {
        0b1111
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareSurfaceModel {
    AvidS1,
    AvidS3,
    AvidS6,
    AvidDock,
    OscTablet8,
    OscTablet16,
    CustomSurface,
}

impl HardwareSurfaceModel {
    pub fn default_bank_width(self) -> ChannelBankWidth {
        match self {
            Self::AvidS1 | Self::AvidDock | Self::OscTablet8 => ChannelBankWidth::Strips8,
            Self::AvidS3 | Self::OscTablet16 => ChannelBankWidth::Strips16,
            Self::AvidS6 => ChannelBankWidth::Strips24,
            Self::CustomSurface => ChannelBankWidth::Strips8,
        }
    }

    pub fn default_softkey_grid(self) -> (u8, u8) {
        match self {
            Self::AvidS1 => (2, 4),
            Self::AvidS3 => (2, 8),
            Self::AvidS6 => (4, 8),
            Self::AvidDock => (4, 4),
            Self::OscTablet8 => (3, 4),
            Self::OscTablet16 => (4, 6),
            Self::CustomSurface => (4, 8),
        }
    }

    pub fn oled_chars_per_line(self) -> usize {
        match self {
            Self::AvidS1 | Self::AvidDock => 8,
            Self::AvidS3 => 10,
            Self::AvidS6 => 12,
            Self::OscTablet8 => 14,
            Self::OscTablet16 => 16,
            Self::CustomSurface => 12,
        }
    }

    pub fn has_rgb_led(self) -> bool {
        true
    }

    pub fn has_oled(self) -> bool {
        true
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AvidS1 => "Avid S1",
            Self::AvidS3 => "Avid S3",
            Self::AvidS6 => "Avid S6",
            Self::AvidDock => "Avid Dock",
            Self::OscTablet8 => "OSC 平板 8 轨",
            Self::OscTablet16 => "OSC 平板 16 轨",
            Self::CustomSurface => "自定义控台",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelBankWidth {
    Strips8,
    Strips16,
    Strips24,
    Strips32,
}

impl ChannelBankWidth {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Strips8 => 8,
            Self::Strips16 => 16,
            Self::Strips24 => 24,
            Self::Strips32 => 32,
        }
    }

    pub fn as_u16(self) -> u16 {
        match self {
            Self::Strips8 => 8,
            Self::Strips16 => 16,
            Self::Strips24 => 24,
            Self::Strips32 => 32,
        }
    }

    pub fn from_u16(value: u16) -> Result<Self, SoftkeyPageBankError> {
        match value {
            8 => Ok(Self::Strips8),
            16 => Ok(Self::Strips16),
            24 => Ok(Self::Strips24),
            32 => Ok(Self::Strips32),
            other => Err(SoftkeyPageBankError::InvalidBankWidth(other)),
        }
    }

    pub fn half_step(self) -> usize {
        self.as_usize() / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoftkeyZone {
    TopStrip,
    BottomStrip,
    LeftSide,
    RightSide,
    TransportWing,
    MasterSection,
    FocusOverlay,
}

impl SoftkeyZone {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::TopStrip => "顶排条带区",
            Self::BottomStrip => "底排条带区",
            Self::LeftSide => "左侧功能区",
            Self::RightSide => "右侧功能区",
            Self::TransportWing => "走带翼区",
            Self::MasterSection => "主控区",
            Self::FocusOverlay => "焦点浮层区",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::TopStrip => "top",
            Self::BottomStrip => "bottom",
            Self::LeftSide => "left",
            Self::RightSide => "right",
            Self::TransportWing => "transport",
            Self::MasterSection => "master",
            Self::FocusOverlay => "focus",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoftkeyPageCategory {
    Transport,
    EditTools,
    MixerView,
    Automation,
    Routing,
    Plugins,
    Markers,
    Macros,
    Custom,
}

impl SoftkeyPageCategory {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Transport => "走带控制",
            Self::EditTools => "剪辑工具",
            Self::MixerView => "混音视图",
            Self::Automation => "自动化",
            Self::Routing => "路由矩阵",
            Self::Plugins => "插件槽位",
            Self::Markers => "标记跳转",
            Self::Macros => "宏指令",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoftkeyTriggerMode {
    Momentary,
    Toggle,
    RadioGroup,
    LongPressDual,
    EncoderPress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LedColorMode {
    Off,
    Solid,
    SlowBlink,
    FastBlink,
    Pulse,
    DoubleFlash,
}

impl LedColorMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Solid => 1,
            Self::SlowBlink => 2,
            Self::FastBlink => 3,
            Self::Pulse => 4,
            Self::DoubleFlash => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn off() -> Self {
        Self { r: 0, g: 0, b: 0 }
    }

    pub fn white() -> Self {
        Self {
            r: 255,
            g: 255,
            b: 255,
        }
    }

    pub fn red() -> Self {
        Self {
            r: 235,
            g: 48,
            b: 48,
        }
    }

    pub fn green() -> Self {
        Self {
            r: 40,
            g: 210,
            b: 92,
        }
    }

    pub fn blue() -> Self {
        Self {
            r: 48,
            g: 132,
            b: 245,
        }
    }

    pub fn amber() -> Self {
        Self {
            r: 245,
            g: 176,
            b: 32,
        }
    }

    pub fn cyan() -> Self {
        Self {
            r: 36,
            g: 204,
            b: 220,
        }
    }

    pub fn magenta() -> Self {
        Self {
            r: 214,
            g: 74,
            b: 214,
        }
    }

    pub fn dim_gray() -> Self {
        Self {
            r: 56,
            g: 60,
            b: 68,
        }
    }

    pub fn manhattan_distance(self, other: Self) -> u16 {
        let dr = (self.r as i16 - other.r as i16).unsigned_abs();
        let dg = (self.g as i16 - other.g as i16).unsigned_abs();
        let db = (self.b as i16 - other.b as i16).unsigned_abs();
        dr + dg + db
    }

    pub fn scaled(self, brightness: u8) -> Self {
        let factor = brightness as u16;
        Self {
            r: ((self.r as u16 * factor) / 255) as u8,
            g: ((self.g as u16 * factor) / 255) as u8,
            b: ((self.b as u16 * factor) / 255) as u8,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OledDisplayStyle {
    Centered,
    LeftAligned,
    SplitTwoLine,
    InvertedHeader,
    BarMeter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FocusSyncScope {
    Independent,
    BankFollowsSelectedTrack,
    SelectedTrackFollowsBank,
    BidirectionalLocked,
    GroupLinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BankNavigationMode {
    SingleChannelLeft,
    SingleChannelRight,
    HalfBankLeft,
    HalfBankRight,
    FullBankLeft,
    FullBankRight,
    JumpToStart,
    JumpToEnd,
    JumpToOffset(usize),
    FollowChannel(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripLockMode {
    Unlocked,
    PinnedLeft,
    PinnedRight,
    AnchoredAbsolute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Bus,
    Aux,
    Vca,
    Master,
    Folder,
}

impl TrackKind {
    pub fn default_color(self) -> RgbColor {
        match self {
            Self::Audio => RgbColor::blue(),
            Self::Midi => RgbColor::cyan(),
            Self::Instrument => RgbColor::green(),
            Self::Bus => RgbColor::amber(),
            Self::Aux => RgbColor::new(150, 110, 240),
            Self::Vca => RgbColor::magenta(),
            Self::Master => RgbColor::red(),
            Self::Folder => RgbColor::dim_gray(),
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Audio => "AUD",
            Self::Midi => "MID",
            Self::Instrument => "INS",
            Self::Bus => "BUS",
            Self::Aux => "AUX",
            Self::Vca => "VCA",
            Self::Master => "MST",
            Self::Folder => "FLD",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoftkeyAction {
    TransportPlay,
    TransportStop,
    TransportRecord,
    TransportLoop,
    BankLeft,
    BankRight,
    NudgeLeft,
    NudgeRight,
    PageNext,
    PagePrev,
    PageJump { page_id: u32 },
    PageBack,
    ToggleMuteFocused,
    ToggleSoloFocused,
    ToggleArmFocused,
    ToggleStripLock { strip_index: u16 },
    SetAutomationMode { mode_code: u8 },
    ToggleMixerView,
    TogglePluginBypass,
    JumpToMarker { marker_id: u32 },
    InvokeMacro { macro_id: u32 },
    OscAddressTrigger { address: String, arg_value: i32 },
    EuConCommand { command_id: u32 },
    Unassigned,
}

impl SoftkeyAction {
    pub fn validate(&self, page_id: u32, slot_id: u16) -> Result<(), SoftkeyPageBankError> {
        match self {
            Self::OscAddressTrigger { address, .. } => {
                if !address.starts_with('/') || address.contains(char::is_whitespace) {
                    return Err(SoftkeyPageBankError::InvalidOscAddress(address.clone()));
                }
                Ok(())
            }
            Self::EuConCommand { command_id } => {
                if *command_id == 0 {
                    return Err(SoftkeyPageBankError::InvalidEuConCommand(format!(
                        "页 {page_id} 槽位 {slot_id} 的 EuCon 命令编号不能为 0"
                    )));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeySlotBinding {
    pub slot_id: u16,
    pub zone: SoftkeyZone,
    pub row: u8,
    pub col: u8,
    pub label_short: String,
    pub label_detail: String,
    pub action: SoftkeyAction,
    pub trigger_mode: SoftkeyTriggerMode,
    pub radio_group_id: Option<u8>,
    pub active_color: RgbColor,
    pub inactive_color: RgbColor,
    pub active_led_mode: LedColorMode,
    pub inactive_led_mode: LedColorMode,
    pub enabled: bool,
    pub active_state: bool,
    pub last_pressed_ms: Option<u64>,
    pub long_press_threshold_ms: u32,
    pub secondary_action: Option<SoftkeyAction>,
}

impl SoftkeySlotBinding {
    pub fn new(
        slot_id: u16,
        zone: SoftkeyZone,
        row: u8,
        col: u8,
        label_short: impl Into<String>,
        label_detail: impl Into<String>,
        action: SoftkeyAction,
    ) -> Self {
        Self {
            slot_id,
            zone,
            row,
            col,
            label_short: label_short.into(),
            label_detail: label_detail.into(),
            action,
            trigger_mode: SoftkeyTriggerMode::Momentary,
            radio_group_id: None,
            active_color: RgbColor::green(),
            inactive_color: RgbColor::dim_gray(),
            active_led_mode: LedColorMode::Solid,
            inactive_led_mode: LedColorMode::Solid,
            enabled: true,
            active_state: false,
            last_pressed_ms: None,
            long_press_threshold_ms: 550,
            secondary_action: None,
        }
    }

    pub fn with_trigger_mode(mut self, mode: SoftkeyTriggerMode) -> Self {
        self.trigger_mode = mode;
        self
    }

    pub fn with_radio_group(mut self, group_id: u8) -> Self {
        self.trigger_mode = SoftkeyTriggerMode::RadioGroup;
        self.radio_group_id = Some(group_id);
        self
    }

    pub fn with_colors(mut self, active: RgbColor, inactive: RgbColor) -> Self {
        self.active_color = active;
        self.inactive_color = inactive;
        self
    }

    pub fn with_led_modes(mut self, active: LedColorMode, inactive: LedColorMode) -> Self {
        self.active_led_mode = active;
        self.inactive_led_mode = inactive;
        self
    }

    pub fn with_secondary_action(mut self, threshold_ms: u32, secondary: SoftkeyAction) -> Self {
        self.trigger_mode = SoftkeyTriggerMode::LongPressDual;
        self.long_press_threshold_ms = threshold_ms;
        self.secondary_action = Some(secondary);
        self
    }

    pub fn current_led_state(&self) -> LedFeedbackState {
        if !self.enabled {
            return LedFeedbackState {
                color: RgbColor::off(),
                mode: LedColorMode::Off,
                brightness: 0,
                dirty_revision: 0,
            };
        }
        if self.active_state {
            LedFeedbackState {
                color: self.active_color,
                mode: self.active_led_mode,
                brightness: 255,
                dirty_revision: 1,
            }
        } else {
            LedFeedbackState {
                color: self.inactive_color,
                mode: self.inactive_led_mode,
                brightness: 112,
                dirty_revision: 1,
            }
        }
    }

    pub fn validate(&self, page_id: u32, rows: u8, cols: u8) -> Result<(), SoftkeyPageBankError> {
        if self.label_short.trim().is_empty() {
            return Err(SoftkeyPageBankError::EmptySlotLabel {
                page_id,
                slot_id: self.slot_id,
            });
        }
        if self.row >= rows || self.col >= cols {
            return Err(SoftkeyPageBankError::SlotOutOfBounds {
                page_id,
                row: self.row,
                col: self.col,
                max_rows: rows,
                max_cols: cols,
            });
        }
        if self.trigger_mode == SoftkeyTriggerMode::RadioGroup && self.radio_group_id.is_none() {
            return Err(SoftkeyPageBankError::RadioGroupRequired {
                page_id,
                slot_id: self.slot_id,
            });
        }
        if !(150..=5000).contains(&self.long_press_threshold_ms) {
            return Err(SoftkeyPageBankError::InvalidLongPressThreshold {
                threshold_ms: self.long_press_threshold_ms,
            });
        }
        self.action.validate(page_id, self.slot_id)?;
        if let Some(secondary) = &self.secondary_action {
            secondary.validate(page_id, self.slot_id)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyPageLayout {
    pub page_id: u32,
    pub name: String,
    pub category: SoftkeyPageCategory,
    pub protocol_mask: u8,
    pub rows: u8,
    pub cols: u8,
    pub slots: BTreeMap<u16, SoftkeySlotBinding>,
    pub locked_slots: BTreeSet<u16>,
    pub inherit_from_page: Option<u32>,
}

impl SoftkeyPageLayout {
    pub fn new(
        page_id: u32,
        name: impl Into<String>,
        category: SoftkeyPageCategory,
        rows: u8,
        cols: u8,
    ) -> Result<Self, SoftkeyPageBankError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(SoftkeyPageBankError::EmptyPageName);
        }
        if rows == 0 || cols == 0 || rows > 16 || cols > 32 {
            return Err(SoftkeyPageBankError::InvalidPageDimensions { rows, cols });
        }
        Ok(Self {
            page_id,
            name: name_str,
            category,
            protocol_mask: ConsoleProtocol::all_mask(),
            rows,
            cols,
            slots: BTreeMap::new(),
            locked_slots: BTreeSet::new(),
            inherit_from_page: None,
        })
    }

    pub fn with_protocol_mask(mut self, mask: u8) -> Self {
        self.protocol_mask = mask;
        self
    }

    pub fn with_inherit_from(mut self, parent_page_id: u32) -> Self {
        self.inherit_from_page = Some(parent_page_id);
        self
    }

    pub fn add_slot(&mut self, slot: SoftkeySlotBinding) -> Result<(), SoftkeyPageBankError> {
        slot.validate(self.page_id, self.rows, self.cols)?;
        if self.slots.contains_key(&slot.slot_id) {
            return Err(SoftkeyPageBankError::DuplicateSlotId {
                page_id: self.page_id,
                slot_id: slot.slot_id,
            });
        }
        for existing in self.slots.values() {
            if existing.zone == slot.zone && existing.row == slot.row && existing.col == slot.col {
                return Err(SoftkeyPageBankError::SlotPositionConflict {
                    page_id: self.page_id,
                    zone: slot.zone,
                    row: slot.row,
                    col: slot.col,
                    existing_slot_id: existing.slot_id,
                });
            }
        }
        self.slots.insert(slot.slot_id, slot);
        Ok(())
    }

    pub fn replace_slot(&mut self, slot: SoftkeySlotBinding) -> Result<(), SoftkeyPageBankError> {
        if self.locked_slots.contains(&slot.slot_id) {
            return Err(SoftkeyPageBankError::SlotLocked {
                page_id: self.page_id,
                slot_id: slot.slot_id,
            });
        }
        slot.validate(self.page_id, self.rows, self.cols)?;
        if !self.slots.contains_key(&slot.slot_id) {
            return Err(SoftkeyPageBankError::SlotNotFound {
                page_id: self.page_id,
                slot_id: slot.slot_id,
            });
        }
        for existing in self.slots.values() {
            if existing.slot_id != slot.slot_id
                && existing.zone == slot.zone
                && existing.row == slot.row
                && existing.col == slot.col
            {
                return Err(SoftkeyPageBankError::SlotPositionConflict {
                    page_id: self.page_id,
                    zone: slot.zone,
                    row: slot.row,
                    col: slot.col,
                    existing_slot_id: existing.slot_id,
                });
            }
        }
        self.slots.insert(slot.slot_id, slot);
        Ok(())
    }

    pub fn remove_slot(
        &mut self,
        slot_id: u16,
    ) -> Result<SoftkeySlotBinding, SoftkeyPageBankError> {
        if self.locked_slots.contains(&slot_id) {
            return Err(SoftkeyPageBankError::SlotLocked {
                page_id: self.page_id,
                slot_id,
            });
        }
        self.slots
            .remove(&slot_id)
            .ok_or(SoftkeyPageBankError::SlotNotFound {
                page_id: self.page_id,
                slot_id,
            })
    }

    pub fn lock_slot(&mut self, slot_id: u16) -> Result<(), SoftkeyPageBankError> {
        if !self.slots.contains_key(&slot_id) {
            return Err(SoftkeyPageBankError::SlotNotFound {
                page_id: self.page_id,
                slot_id,
            });
        }
        self.locked_slots.insert(slot_id);
        Ok(())
    }

    pub fn unlock_slot(&mut self, slot_id: u16) {
        self.locked_slots.remove(&slot_id);
    }

    pub fn supports_protocol(&self, protocol: ConsoleProtocol) -> bool {
        (self.protocol_mask & protocol.mask_bit()) != 0
    }

    pub fn slots_in_zone(&self, zone: SoftkeyZone) -> Vec<&SoftkeySlotBinding> {
        self.slots.values().filter(|s| s.zone == zone).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyDispatchEvent {
    pub page_id: u32,
    pub slot_id: u16,
    pub action: SoftkeyAction,
    pub is_long_press: bool,
    pub timestamp_ms: u64,
    pub new_active_state: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftkeyPageSet {
    pub pages: BTreeMap<u32, SoftkeyPageLayout>,
    pub page_order: Vec<u32>,
    pub active_page_id: Option<u32>,
    pub page_locked: bool,
    pub history: Vec<u32>,
    pub max_history_len: usize,
}

impl Default for SoftkeyPageSet {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftkeyPageSet {
    pub fn new() -> Self {
        Self {
            pages: BTreeMap::new(),
            page_order: Vec::new(),
            active_page_id: None,
            page_locked: false,
            history: Vec::new(),
            max_history_len: 32,
        }
    }

    pub fn add_page(&mut self, page: SoftkeyPageLayout) -> Result<(), SoftkeyPageBankError> {
        if self.pages.contains_key(&page.page_id) {
            return Err(SoftkeyPageBankError::DuplicatePageId(page.page_id));
        }
        if let Some(parent_id) = page.inherit_from_page {
            self.check_inheritance_cycle(page.page_id, parent_id)?;
        }
        let id = page.page_id;
        self.pages.insert(id, page);
        self.page_order.push(id);
        if self.active_page_id.is_none() {
            self.active_page_id = Some(id);
        }
        Ok(())
    }

    fn check_inheritance_cycle(
        &self,
        new_page_id: u32,
        parent_id: u32,
    ) -> Result<(), SoftkeyPageBankError> {
        let mut current = Some(parent_id);
        let mut visited = BTreeSet::new();
        visited.insert(new_page_id);
        while let Some(id) = current {
            if !visited.insert(id) {
                return Err(SoftkeyPageBankError::InheritanceCycle {
                    page_id: new_page_id,
                    ancestor_id: id,
                });
            }
            current = self.pages.get(&id).and_then(|p| p.inherit_from_page);
        }
        Ok(())
    }

    pub fn active_page(&self) -> Option<&SoftkeyPageLayout> {
        self.active_page_id.and_then(|id| self.pages.get(&id))
    }

    pub fn active_page_mut(&mut self) -> Option<&mut SoftkeyPageLayout> {
        self.active_page_id.and_then(|id| self.pages.get_mut(&id))
    }

    pub fn resolve_effective_slots(
        &self,
        page_id: u32,
    ) -> Result<BTreeMap<u16, SoftkeySlotBinding>, SoftkeyPageBankError> {
        if !self.pages.contains_key(&page_id) {
            return Err(SoftkeyPageBankError::PageNotFound(page_id));
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = Some(page_id);
        while let Some(id) = cursor {
            if !visited.insert(id) {
                return Err(SoftkeyPageBankError::InheritanceCycle {
                    page_id,
                    ancestor_id: id,
                });
            }
            if let Some(page) = self.pages.get(&id) {
                chain.push(page);
                cursor = page.inherit_from_page;
            } else {
                return Err(SoftkeyPageBankError::PageNotFound(id));
            }
        }
        chain.reverse();
        let mut merged = BTreeMap::new();
        for page in chain {
            for (slot_id, binding) in &page.slots {
                merged.insert(*slot_id, binding.clone());
            }
        }
        Ok(merged)
    }

    pub fn jump_to_page(&mut self, page_id: u32) -> Result<u32, SoftkeyPageBankError> {
        if !self.pages.contains_key(&page_id) {
            return Err(SoftkeyPageBankError::PageNotFound(page_id));
        }
        if let Some(current) = self.active_page_id {
            if current == page_id {
                return Ok(page_id);
            }
            if self.page_locked {
                return Err(SoftkeyPageBankError::PageLocked(current));
            }
            self.push_history(current);
        }
        self.active_page_id = Some(page_id);
        Ok(page_id)
    }

    pub fn next_page(&mut self) -> Result<u32, SoftkeyPageBankError> {
        let Some(current) = self.active_page_id else {
            return Err(SoftkeyPageBankError::PageNotFound(0));
        };
        if self.page_locked {
            return Err(SoftkeyPageBankError::PageLocked(current));
        }
        if self.page_order.is_empty() {
            return Err(SoftkeyPageBankError::PageNotFound(current));
        }
        let pos = self
            .page_order
            .iter()
            .position(|id| *id == current)
            .unwrap_or(0);
        let next_id = self.page_order[(pos + 1) % self.page_order.len()];
        if next_id != current {
            self.push_history(current);
        }
        self.active_page_id = Some(next_id);
        Ok(next_id)
    }

    pub fn prev_page(&mut self) -> Result<u32, SoftkeyPageBankError> {
        let Some(current) = self.active_page_id else {
            return Err(SoftkeyPageBankError::PageNotFound(0));
        };
        if self.page_locked {
            return Err(SoftkeyPageBankError::PageLocked(current));
        }
        if self.page_order.is_empty() {
            return Err(SoftkeyPageBankError::PageNotFound(current));
        }
        let pos = self
            .page_order
            .iter()
            .position(|id| *id == current)
            .unwrap_or(0);
        let prev_idx = if pos == 0 {
            self.page_order.len() - 1
        } else {
            pos - 1
        };
        let prev_id = self.page_order[prev_idx];
        if prev_id != current {
            self.push_history(current);
        }
        self.active_page_id = Some(prev_id);
        Ok(prev_id)
    }

    pub fn jump_to_category(
        &mut self,
        category: SoftkeyPageCategory,
    ) -> Result<u32, SoftkeyPageBankError> {
        let target = self
            .page_order
            .iter()
            .copied()
            .find(|id| self.pages.get(id).map(|p| p.category) == Some(category))
            .ok_or(SoftkeyPageBankError::PageNotFound(0))?;
        self.jump_to_page(target)
    }

    pub fn go_back(&mut self) -> Result<u32, SoftkeyPageBankError> {
        if let Some(current) = self.active_page_id {
            if self.page_locked {
                return Err(SoftkeyPageBankError::PageLocked(current));
            }
        }
        let prev_id = self
            .history
            .pop()
            .ok_or(SoftkeyPageBankError::PageHistoryEmpty)?;
        if !self.pages.contains_key(&prev_id) {
            return Err(SoftkeyPageBankError::PageNotFound(prev_id));
        }
        self.active_page_id = Some(prev_id);
        Ok(prev_id)
    }

    fn push_history(&mut self, page_id: u32) {
        self.history.push(page_id);
        if self.history.len() > self.max_history_len {
            let overflow = self.history.len() - self.max_history_len;
            self.history.drain(0..overflow);
        }
    }

    pub fn handle_press(
        &mut self,
        slot_id: u16,
        now_ms: u64,
    ) -> Result<Option<SoftkeyDispatchEvent>, SoftkeyPageBankError> {
        let page_id = self
            .active_page_id
            .ok_or(SoftkeyPageBankError::PageNotFound(0))?;
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(SoftkeyPageBankError::PageNotFound(page_id))?;
        let (trigger_mode, radio_group_id, enabled, action, new_state) = {
            let slot = page
                .slots
                .get_mut(&slot_id)
                .ok_or(SoftkeyPageBankError::SlotNotFound { page_id, slot_id })?;
            if !slot.enabled {
                return Ok(None);
            }
            slot.last_pressed_ms = Some(now_ms);
            let next_state = match slot.trigger_mode {
                SoftkeyTriggerMode::Momentary | SoftkeyTriggerMode::EncoderPress => true,
                SoftkeyTriggerMode::Toggle => !slot.active_state,
                SoftkeyTriggerMode::RadioGroup => true,
                SoftkeyTriggerMode::LongPressDual => slot.active_state,
            };
            slot.active_state = next_state;
            (
                slot.trigger_mode,
                slot.radio_group_id,
                slot.enabled,
                slot.action.clone(),
                next_state,
            )
        };
        if !enabled {
            return Ok(None);
        }
        if trigger_mode == SoftkeyTriggerMode::RadioGroup {
            if let Some(group_id) = radio_group_id {
                for other in page.slots.values_mut() {
                    if other.slot_id != slot_id && other.radio_group_id == Some(group_id) {
                        other.active_state = false;
                    }
                }
            }
        }
        if trigger_mode == SoftkeyTriggerMode::LongPressDual {
            return Ok(None);
        }
        Ok(Some(SoftkeyDispatchEvent {
            page_id,
            slot_id,
            action,
            is_long_press: false,
            timestamp_ms: now_ms,
            new_active_state: new_state,
        }))
    }

    pub fn handle_release(
        &mut self,
        slot_id: u16,
        now_ms: u64,
    ) -> Result<Option<SoftkeyDispatchEvent>, SoftkeyPageBankError> {
        let page_id = self
            .active_page_id
            .ok_or(SoftkeyPageBankError::PageNotFound(0))?;
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(SoftkeyPageBankError::PageNotFound(page_id))?;
        let slot = page
            .slots
            .get_mut(&slot_id)
            .ok_or(SoftkeyPageBankError::SlotNotFound { page_id, slot_id })?;
        let pressed_at = slot.last_pressed_ms.take();
        match slot.trigger_mode {
            SoftkeyTriggerMode::Momentary | SoftkeyTriggerMode::EncoderPress => {
                slot.active_state = false;
                Ok(None)
            }
            SoftkeyTriggerMode::LongPressDual => {
                let elapsed = pressed_at.map(|t| now_ms.saturating_sub(t)).unwrap_or(0);
                let is_long = elapsed >= slot.long_press_threshold_ms as u64;
                let action = if is_long {
                    slot.secondary_action
                        .clone()
                        .unwrap_or_else(|| slot.action.clone())
                } else {
                    slot.action.clone()
                };
                slot.active_state = !slot.active_state;
                Ok(Some(SoftkeyDispatchEvent {
                    page_id,
                    slot_id,
                    action,
                    is_long_press: is_long,
                    timestamp_ms: now_ms,
                    new_active_state: slot.active_state,
                }))
            }
            SoftkeyTriggerMode::Toggle | SoftkeyTriggerMode::RadioGroup => Ok(None),
        }
    }

    pub fn filter_pages_for_protocol(&self, protocol: ConsoleProtocol) -> Vec<u32> {
        self.page_order
            .iter()
            .copied()
            .filter(|id| {
                self.pages
                    .get(id)
                    .map(|p| p.supports_protocol(protocol))
                    .unwrap_or(false)
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelDescriptor {
    pub channel_id: u64,
    pub name: String,
    pub short_name: String,
    pub kind: TrackKind,
    pub color: RgbColor,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub selected: bool,
    pub visible: bool,
    pub order_index: usize,
    pub group_id: Option<u32>,
    pub vca_parent_id: Option<u64>,
}

impl ChannelDescriptor {
    pub fn new(
        channel_id: u64,
        name: impl Into<String>,
        kind: TrackKind,
        order_index: usize,
    ) -> Self {
        let full_name = name.into();
        let short_name = truncate_oled_text(&full_name, 8);
        Self {
            channel_id,
            name: full_name,
            short_name,
            kind,
            color: kind.default_color(),
            muted: false,
            soloed: false,
            armed: false,
            selected: false,
            visible: true,
            order_index,
            group_id: None,
            vca_parent_id: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedStripEntry {
    pub strip_index: u16,
    pub channel_id: u64,
    pub mode: StripLockMode,
    pub pinned_at_ms: u64,
    pub label_override: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStripMapping {
    pub strip_index: u16,
    pub channel_id: Option<u64>,
    pub display_name: String,
    pub short_name: String,
    pub kind: Option<TrackKind>,
    pub color: RgbColor,
    pub is_locked: bool,
    pub lock_mode: StripLockMode,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub selected: bool,
    pub is_blank: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankWindowState {
    pub bank_width: ChannelBankWidth,
    pub bank_offset: usize,
    pub locked_strips: BTreeMap<u16, LockedStripEntry>,
    pub hidden_channel_ids: BTreeSet<u64>,
    pub solo_visible_group_id: Option<u32>,
}

impl BankWindowState {
    pub fn new(bank_width: ChannelBankWidth) -> Self {
        Self {
            bank_width,
            bank_offset: 0,
            locked_strips: BTreeMap::new(),
            hidden_channel_ids: BTreeSet::new(),
            solo_visible_group_id: None,
        }
    }

    pub fn set_bank_width(&mut self, new_width: ChannelBankWidth) {
        self.bank_width = new_width;
        let max_idx = new_width.as_u16();
        self.locked_strips.retain(|idx, _| *idx < max_idx);
    }

    pub fn lock_strip(
        &mut self,
        channels: &[ChannelDescriptor],
        strip_index: u16,
        channel_id: u64,
        mode: StripLockMode,
        now_ms: u64,
    ) -> Result<(), SoftkeyPageBankError> {
        let width_u16 = self.bank_width.as_u16();
        if strip_index >= width_u16 {
            return Err(SoftkeyPageBankError::StripIndexOutOfRange {
                strip_index,
                bank_width: width_u16,
            });
        }
        if mode == StripLockMode::Unlocked {
            self.locked_strips.remove(&strip_index);
            return Ok(());
        }
        let ch = channels
            .iter()
            .find(|c| c.channel_id == channel_id)
            .ok_or(SoftkeyPageBankError::ChannelNotFound(channel_id))?;
        if !ch.visible || self.hidden_channel_ids.contains(&channel_id) {
            return Err(SoftkeyPageBankError::ChannelHidden(channel_id));
        }
        if let Some(existing) = self.locked_strips.get(&strip_index) {
            if existing.channel_id != channel_id {
                return Err(SoftkeyPageBankError::LockedStripConflict {
                    strip_index,
                    existing_channel_id: existing.channel_id,
                });
            }
        }
        self.locked_strips.insert(
            strip_index,
            LockedStripEntry {
                strip_index,
                channel_id,
                mode,
                pinned_at_ms: now_ms,
                label_override: None,
            },
        );
        Ok(())
    }

    pub fn unlock_strip(&mut self, strip_index: u16) -> Option<LockedStripEntry> {
        self.locked_strips.remove(&strip_index)
    }

    pub fn clear_locks(&mut self) {
        self.locked_strips.clear();
    }

    pub fn unlocked_slot_count(&self) -> usize {
        self.bank_width
            .as_usize()
            .saturating_sub(self.locked_strips.len())
    }

    pub fn visible_scrollable_channels<'a>(
        &self,
        channels: &'a [ChannelDescriptor],
    ) -> Vec<&'a ChannelDescriptor> {
        let locked_ids: BTreeSet<u64> = self.locked_strips.values().map(|e| e.channel_id).collect();
        let mut list: Vec<&ChannelDescriptor> = channels
            .iter()
            .filter(|c| {
                c.visible
                    && !self.hidden_channel_ids.contains(&c.channel_id)
                    && !locked_ids.contains(&c.channel_id)
                    && match self.solo_visible_group_id {
                        Some(gid) => c.group_id == Some(gid),
                        None => true,
                    }
            })
            .collect();
        list.sort_by_key(|c| (c.order_index, c.channel_id));
        list
    }

    pub fn page_count(&self, channels: &[ChannelDescriptor]) -> usize {
        let scrollable = self.visible_scrollable_channels(channels).len();
        let window = self.unlocked_slot_count();
        if window == 0 || scrollable == 0 {
            return 1;
        }
        scrollable.div_ceil(window)
    }

    pub fn current_page_index(&self, channels: &[ChannelDescriptor]) -> usize {
        let window = self.unlocked_slot_count();
        if window == 0 {
            return 0;
        }
        let max_page = self.page_count(channels).saturating_sub(1);
        (self.bank_offset / window).min(max_page)
    }

    pub fn clamp_offset(&mut self, channels: &[ChannelDescriptor]) {
        let scrollable = self.visible_scrollable_channels(channels).len();
        let window = self.unlocked_slot_count();
        if window == 0 || scrollable <= window {
            self.bank_offset = 0;
            return;
        }
        let max_offset = scrollable - window;
        if self.bank_offset > max_offset {
            self.bank_offset = max_offset;
        }
    }

    pub fn navigate(
        &mut self,
        channels: &[ChannelDescriptor],
        mode: BankNavigationMode,
    ) -> Result<usize, SoftkeyPageBankError> {
        let window = self.unlocked_slot_count();
        if window == 0 {
            return Err(SoftkeyPageBankError::TooManyLockedStrips {
                locked: self.locked_strips.len(),
                bank_width: self.bank_width.as_usize(),
            });
        }
        let scrollable = self.visible_scrollable_channels(channels);
        let max_offset = scrollable.len().saturating_sub(window);
        let half = (window / 2).max(1);
        match mode {
            BankNavigationMode::SingleChannelLeft => {
                self.bank_offset = self.bank_offset.saturating_sub(1);
            }
            BankNavigationMode::SingleChannelRight => {
                self.bank_offset = self.bank_offset.saturating_add(1).min(max_offset);
            }
            BankNavigationMode::HalfBankLeft => {
                self.bank_offset = self.bank_offset.saturating_sub(half);
            }
            BankNavigationMode::HalfBankRight => {
                self.bank_offset = self.bank_offset.saturating_add(half).min(max_offset);
            }
            BankNavigationMode::FullBankLeft => {
                self.bank_offset = self.bank_offset.saturating_sub(window);
            }
            BankNavigationMode::FullBankRight => {
                self.bank_offset = self.bank_offset.saturating_add(window).min(max_offset);
            }
            BankNavigationMode::JumpToStart => {
                self.bank_offset = 0;
            }
            BankNavigationMode::JumpToEnd => {
                self.bank_offset = max_offset;
            }
            BankNavigationMode::JumpToOffset(offset) => {
                self.bank_offset = offset.min(max_offset);
            }
            BankNavigationMode::FollowChannel(channel_id) => {
                if self
                    .locked_strips
                    .values()
                    .any(|entry| entry.channel_id == channel_id)
                {
                    return Ok(self.bank_offset);
                }
                let pos = scrollable
                    .iter()
                    .position(|c| c.channel_id == channel_id)
                    .ok_or(SoftkeyPageBankError::ChannelNotFound(channel_id))?;
                if pos < self.bank_offset {
                    self.bank_offset = pos;
                } else if pos >= self.bank_offset + window {
                    self.bank_offset = (pos + 1).saturating_sub(window).min(max_offset);
                }
            }
        }
        Ok(self.bank_offset)
    }

    pub fn resolve_strips(&self, channels: &[ChannelDescriptor]) -> Vec<ResolvedStripMapping> {
        let width = self.bank_width.as_u16();
        let by_id: BTreeMap<u64, &ChannelDescriptor> =
            channels.iter().map(|c| (c.channel_id, c)).collect();
        let scrollable = self.visible_scrollable_channels(channels);
        let mut cursor = self.bank_offset;
        let mut result = Vec::with_capacity(self.bank_width.as_usize());

        for strip_index in 0..width {
            if let Some(lock_entry) = self.locked_strips.get(&strip_index) {
                if let Some(ch) = by_id.get(&lock_entry.channel_id) {
                    let display_name = lock_entry
                        .label_override
                        .clone()
                        .unwrap_or_else(|| ch.name.clone());
                    let short_name = truncate_oled_text(&display_name, 8);
                    result.push(ResolvedStripMapping {
                        strip_index,
                        channel_id: Some(ch.channel_id),
                        display_name,
                        short_name,
                        kind: Some(ch.kind),
                        color: ch.color,
                        is_locked: true,
                        lock_mode: lock_entry.mode,
                        muted: ch.muted,
                        soloed: ch.soloed,
                        armed: ch.armed,
                        selected: ch.selected,
                        is_blank: false,
                    });
                    continue;
                }
            }
            if let Some(ch) = scrollable.get(cursor) {
                cursor += 1;
                result.push(ResolvedStripMapping {
                    strip_index,
                    channel_id: Some(ch.channel_id),
                    display_name: ch.name.clone(),
                    short_name: ch.short_name.clone(),
                    kind: Some(ch.kind),
                    color: ch.color,
                    is_locked: false,
                    lock_mode: StripLockMode::Unlocked,
                    muted: ch.muted,
                    soloed: ch.soloed,
                    armed: ch.armed,
                    selected: ch.selected,
                    is_blank: false,
                });
            } else {
                result.push(ResolvedStripMapping {
                    strip_index,
                    channel_id: None,
                    display_name: String::new(),
                    short_name: String::new(),
                    kind: None,
                    color: RgbColor::off(),
                    is_locked: false,
                    lock_mode: StripLockMode::Unlocked,
                    muted: false,
                    soloed: false,
                    armed: false,
                    selected: false,
                    is_blank: true,
                });
            }
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackThrottlePolicy {
    pub led_min_interval_ms: u32,
    pub oled_min_interval_ms: u32,
    pub max_burst_packets: u16,
    pub color_delta_threshold: u16,
    pub coalesce_same_target: bool,
}

impl Default for FeedbackThrottlePolicy {
    fn default() -> Self {
        Self {
            led_min_interval_ms: 25,
            oled_min_interval_ms: 60,
            max_burst_packets: 24,
            color_delta_threshold: 12,
            coalesce_same_target: true,
        }
    }
}

impl FeedbackThrottlePolicy {
    pub fn validate(&self) -> Result<(), SoftkeyPageBankError> {
        if self.max_burst_packets == 0 {
            return Err(SoftkeyPageBankError::InvalidThrottlePolicy(
                "单次突发包上限不能为 0".to_string(),
            ));
        }
        if self.color_delta_threshold > 765 {
            return Err(SoftkeyPageBankError::InvalidThrottlePolicy(
                "LED 色彩差异阈值不能超过 765".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedFeedbackState {
    pub color: RgbColor,
    pub mode: LedColorMode,
    pub brightness: u8,
    pub dirty_revision: u64,
}

impl LedFeedbackState {
    pub fn semantically_equal(&self, other: &Self, color_threshold: u16) -> bool {
        self.mode == other.mode
            && self.brightness == other.brightness
            && self.color.manhattan_distance(other.color) <= color_threshold
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OledFeedbackState {
    pub line1: String,
    pub line2: String,
    pub style: OledDisplayStyle,
    pub inverted: bool,
    pub meter_percent: u8,
    pub dirty_revision: u64,
}

impl OledFeedbackState {
    pub fn semantically_equal(&self, other: &Self) -> bool {
        self.line1 == other.line1
            && self.line2 == other.line2
            && self.style == other.style
            && self.inverted == other.inverted
            && self.meter_percent == other.meter_percent
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackTarget {
    Softkey { page_id: u32, slot_id: u16 },
    StripLed { strip_index: u16 },
    StripOled { strip_index: u16 },
    PageHeader { zone: SoftkeyZone },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackPacket {
    pub sequence: u64,
    pub protocol: ConsoleProtocol,
    pub timestamp_ms: u64,
    pub target: FeedbackTarget,
    pub osc_address: String,
    pub eucon_command: String,
    pub led: Option<LedFeedbackState>,
    pub oled: Option<OledFeedbackState>,
    pub is_keyframe: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FeedbackMetrics {
    pub emitted_packets: u64,
    pub suppressed_unchanged: u64,
    pub throttled_deferred: u64,
    pub coalesced_updates: u64,
    pub keyframes_emitted: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceFeedbackDiffEngine {
    pub console_id: u32,
    pub protocol: ConsoleProtocol,
    pub oled_chars_per_line: usize,
    pub policy: FeedbackThrottlePolicy,
    pub last_sent_led: BTreeMap<FeedbackTarget, LedFeedbackState>,
    pub last_sent_oled: BTreeMap<FeedbackTarget, OledFeedbackState>,
    pub last_sent_ms: BTreeMap<FeedbackTarget, u64>,
    pub pending_led: BTreeMap<FeedbackTarget, LedFeedbackState>,
    pub pending_oled: BTreeMap<FeedbackTarget, OledFeedbackState>,
    pub next_sequence: u64,
    pub metrics: FeedbackMetrics,
}

impl SurfaceFeedbackDiffEngine {
    pub fn new(
        console_id: u32,
        protocol: ConsoleProtocol,
        oled_chars_per_line: usize,
        policy: FeedbackThrottlePolicy,
    ) -> Result<Self, SoftkeyPageBankError> {
        policy.validate()?;
        Ok(Self {
            console_id,
            protocol,
            oled_chars_per_line: oled_chars_per_line.max(4),
            policy,
            last_sent_led: BTreeMap::new(),
            last_sent_oled: BTreeMap::new(),
            last_sent_ms: BTreeMap::new(),
            pending_led: BTreeMap::new(),
            pending_oled: BTreeMap::new(),
            next_sequence: 1,
            metrics: FeedbackMetrics::default(),
        })
    }

    pub fn stage_led(&mut self, target: FeedbackTarget, state: LedFeedbackState) {
        if let Some(prev) = self.last_sent_led.get(&target) {
            if prev.semantically_equal(&state, self.policy.color_delta_threshold) {
                self.metrics.suppressed_unchanged += 1;
                return;
            }
        }
        if self.policy.coalesce_same_target && self.pending_led.contains_key(&target) {
            self.metrics.coalesced_updates += 1;
        }
        self.pending_led.insert(target, state);
    }

    pub fn stage_oled(&mut self, target: FeedbackTarget, mut state: OledFeedbackState) {
        state.line1 = truncate_oled_text(&state.line1, self.oled_chars_per_line);
        state.line2 = truncate_oled_text(&state.line2, self.oled_chars_per_line);
        state.meter_percent = state.meter_percent.min(100);
        if let Some(prev) = self.last_sent_oled.get(&target) {
            if prev.semantically_equal(&state) {
                self.metrics.suppressed_unchanged += 1;
                return;
            }
        }
        if self.policy.coalesce_same_target && self.pending_oled.contains_key(&target) {
            self.metrics.coalesced_updates += 1;
        }
        self.pending_oled.insert(target, state);
    }

    pub fn flush(&mut self, now_ms: u64) -> Vec<FeedbackPacket> {
        let mut packets = Vec::new();
        let budget = self.policy.max_burst_packets as usize;

        let led_keys: Vec<FeedbackTarget> = self.pending_led.keys().copied().collect();
        for target in led_keys {
            if packets.len() >= budget {
                self.metrics.throttled_deferred += 1;
                break;
            }
            let min_gap = self.policy.led_min_interval_ms as u64;
            if let Some(last_ms) = self.last_sent_ms.get(&target) {
                if now_ms.saturating_sub(*last_ms) < min_gap {
                    self.metrics.throttled_deferred += 1;
                    continue;
                }
            }
            if let Some(state) = self.pending_led.remove(&target) {
                let packet = self.build_packet(target, now_ms, Some(state), None, false);
                self.last_sent_led.insert(target, state);
                self.last_sent_ms.insert(target, now_ms);
                packets.push(packet);
                self.metrics.emitted_packets += 1;
            }
        }

        let oled_keys: Vec<FeedbackTarget> = self.pending_oled.keys().copied().collect();
        for target in oled_keys {
            if packets.len() >= budget {
                self.metrics.throttled_deferred += 1;
                break;
            }
            let min_gap = self.policy.oled_min_interval_ms as u64;
            if let Some(last_ms) = self.last_sent_ms.get(&target) {
                if now_ms.saturating_sub(*last_ms) < min_gap {
                    self.metrics.throttled_deferred += 1;
                    continue;
                }
            }
            if let Some(state) = self.pending_oled.remove(&target) {
                let packet = self.build_packet(target, now_ms, None, Some(state.clone()), false);
                self.last_sent_oled.insert(target, state);
                self.last_sent_ms.insert(target, now_ms);
                packets.push(packet);
                self.metrics.emitted_packets += 1;
            }
        }
        packets
    }

    pub fn force_full_refresh(&mut self, now_ms: u64) -> Vec<FeedbackPacket> {
        let mut packets = Vec::new();
        let all_led: Vec<(FeedbackTarget, LedFeedbackState)> =
            self.last_sent_led.iter().map(|(k, v)| (*k, *v)).collect();
        for (target, state) in all_led {
            let packet = self.build_packet(target, now_ms, Some(state), None, true);
            self.last_sent_ms.insert(target, now_ms);
            packets.push(packet);
            self.metrics.emitted_packets += 1;
            self.metrics.keyframes_emitted += 1;
        }
        let all_oled: Vec<(FeedbackTarget, OledFeedbackState)> = self
            .last_sent_oled
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        for (target, state) in all_oled {
            let packet = self.build_packet(target, now_ms, None, Some(state), true);
            self.last_sent_ms.insert(target, now_ms);
            packets.push(packet);
            self.metrics.emitted_packets += 1;
            self.metrics.keyframes_emitted += 1;
        }
        packets
    }

    pub fn pending_count(&self) -> usize {
        self.pending_led.len() + self.pending_oled.len()
    }

    fn build_packet(
        &mut self,
        target: FeedbackTarget,
        timestamp_ms: u64,
        led: Option<LedFeedbackState>,
        oled: Option<OledFeedbackState>,
        is_keyframe: bool,
    ) -> FeedbackPacket {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        let osc_address = format_osc_target_address(self.console_id, target);
        let eucon_command = format_eucon_target_command(self.console_id, target);
        FeedbackPacket {
            sequence,
            protocol: self.protocol,
            timestamp_ms,
            target,
            osc_address,
            eucon_command,
            led,
            oled,
            is_keyframe,
        }
    }
}

pub fn format_osc_target_address(console_id: u32, target: FeedbackTarget) -> String {
    match target {
        FeedbackTarget::Softkey { page_id, slot_id } => {
            format!("/daw/surface/{console_id}/softkey/{page_id}/{slot_id}")
        }
        FeedbackTarget::StripLed { strip_index } => {
            format!("/daw/surface/{console_id}/strip/{strip_index}/led")
        }
        FeedbackTarget::StripOled { strip_index } => {
            format!("/daw/surface/{console_id}/strip/{strip_index}/oled")
        }
        FeedbackTarget::PageHeader { zone } => {
            format!("/daw/surface/{console_id}/page/{}/header", zone.slug())
        }
    }
}

pub fn format_eucon_target_command(console_id: u32, target: FeedbackTarget) -> String {
    match target {
        FeedbackTarget::Softkey { page_id, slot_id } => {
            format!("EUCON:{console_id}:SK:{page_id}:{slot_id}")
        }
        FeedbackTarget::StripLed { strip_index } => {
            format!("EUCON:{console_id}:STR:{strip_index}:LED")
        }
        FeedbackTarget::StripOled { strip_index } => {
            format!("EUCON:{console_id}:STR:{strip_index}:OLED")
        }
        FeedbackTarget::PageHeader { zone } => {
            format!("EUCON:{console_id}:HDR:{}", zone.slug())
        }
    }
}

pub fn truncate_oled_text(text: &str, max_cols: usize) -> String {
    if max_cols == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut cols = 0usize;
    for ch in text.chars() {
        let w = if ch.is_ascii() { 1 } else { 2 };
        if cols + w > max_cols {
            break;
        }
        out.push(ch);
        cols += w;
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusSyncEventKind {
    ChannelFocusPropagated,
    BankOffsetPropagated,
    PagePropagated,
    ConsoleMarkedOffline,
    ConsoleReconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusSyncEvent {
    pub source_console_id: u32,
    pub sync_group_id: u32,
    pub target_console_id: u32,
    pub kind: FocusSyncEventKind,
    pub channel_id: Option<u64>,
    pub new_bank_offset: Option<usize>,
    pub new_page_id: Option<u32>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleInstance {
    pub console_id: u32,
    pub name: String,
    pub protocol: ConsoleProtocol,
    pub model: HardwareSurfaceModel,
    pub focus_scope: FocusSyncScope,
    pub sync_group_id: u32,
    pub connected: bool,
    pub last_heartbeat_ms: u64,
    pub focused_channel_id: Option<u64>,
    pub bank_state: BankWindowState,
    pub page_set: SoftkeyPageSet,
    pub feedback: SurfaceFeedbackDiffEngine,
}

impl ConsoleInstance {
    pub fn new(
        console_id: u32,
        name: impl Into<String>,
        protocol: ConsoleProtocol,
        model: HardwareSurfaceModel,
        sync_group_id: u32,
        focus_scope: FocusSyncScope,
        policy: FeedbackThrottlePolicy,
        now_ms: u64,
    ) -> Result<Self, SoftkeyPageBankError> {
        if sync_group_id == 0 {
            return Err(SoftkeyPageBankError::InvalidSyncGroup(sync_group_id));
        }
        let bank_width = model.default_bank_width();
        let oled_chars = model.oled_chars_per_line();
        let page_set = if protocol.supports_eucon() {
            build_standard_eucon_page_set(model)?
        } else {
            build_standard_osc_page_set(model)?
        };
        let feedback = SurfaceFeedbackDiffEngine::new(console_id, protocol, oled_chars, policy)?;
        Ok(Self {
            console_id,
            name: name.into(),
            protocol,
            model,
            focus_scope,
            sync_group_id,
            connected: true,
            last_heartbeat_ms: now_ms,
            focused_channel_id: None,
            bank_state: BankWindowState::new(bank_width),
            page_set,
            feedback,
        })
    }

    pub fn stage_surface_feedback(&mut self, channels: &[ChannelDescriptor]) {
        let strips = self.bank_state.resolve_strips(channels);
        for strip in strips {
            let led_color = if strip.is_blank {
                RgbColor::off()
            } else if strip.muted {
                RgbColor::amber()
            } else if strip.selected {
                RgbColor::white()
            } else if strip.armed {
                RgbColor::red()
            } else {
                strip.color
            };
            let led_mode = if strip.is_blank {
                LedColorMode::Off
            } else if strip.soloed {
                LedColorMode::FastBlink
            } else if strip.armed {
                LedColorMode::Pulse
            } else {
                LedColorMode::Solid
            };
            let brightness = if strip.is_blank {
                0
            } else if strip.selected || strip.is_locked {
                255
            } else {
                148
            };
            self.feedback.stage_led(
                FeedbackTarget::StripLed {
                    strip_index: strip.strip_index,
                },
                LedFeedbackState {
                    color: led_color,
                    mode: led_mode,
                    brightness,
                    dirty_revision: 1,
                },
            );
            let line2 = if strip.is_blank {
                String::new()
            } else if strip.is_locked {
                format!("L:{}", strip.kind.map(|k| k.short_tag()).unwrap_or("---"))
            } else if strip.muted {
                "静音".to_string()
            } else if strip.soloed {
                "独奏".to_string()
            } else if strip.armed {
                "预录".to_string()
            } else {
                strip
                    .kind
                    .map(|k| k.short_tag().to_string())
                    .unwrap_or_default()
            };
            self.feedback.stage_oled(
                FeedbackTarget::StripOled {
                    strip_index: strip.strip_index,
                },
                OledFeedbackState {
                    line1: strip.short_name,
                    line2,
                    style: if strip.selected {
                        OledDisplayStyle::InvertedHeader
                    } else {
                        OledDisplayStyle::SplitTwoLine
                    },
                    inverted: strip.selected,
                    meter_percent: 0,
                    dirty_revision: 1,
                },
            );
        }
        if let Some(page_id) = self.page_set.active_page_id {
            if let Some(page) = self.page_set.pages.get(&page_id) {
                self.feedback.stage_oled(
                    FeedbackTarget::PageHeader {
                        zone: SoftkeyZone::TopStrip,
                    },
                    OledFeedbackState {
                        line1: page.name.clone(),
                        line2: page.category.display_name().to_string(),
                        style: OledDisplayStyle::Centered,
                        inverted: self.page_set.page_locked,
                        meter_percent: 0,
                        dirty_revision: page_id as u64,
                    },
                );
                for slot in page.slots.values() {
                    self.feedback.stage_led(
                        FeedbackTarget::Softkey {
                            page_id,
                            slot_id: slot.slot_id,
                        },
                        slot.current_led_state(),
                    );
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorSnapshot {
    pub total_consoles: usize,
    pub connected_consoles: usize,
    pub total_channels: usize,
    pub total_emitted_packets: u64,
    pub total_suppressed_unchanged: u64,
    pub total_coalesced_updates: u64,
    pub active_bank_offsets: BTreeMap<u32, usize>,
    pub active_pages: BTreeMap<u32, Option<u32>>,
    pub focused_channels: BTreeMap<u32, Option<u64>>,
    pub focus_drift_groups: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiConsoleCoordinator {
    pub channels: Vec<ChannelDescriptor>,
    pub consoles: BTreeMap<u32, ConsoleInstance>,
    pub heartbeat_timeout_ms: u64,
    pub sync_log: Vec<FocusSyncEvent>,
}

impl Default for MultiConsoleCoordinator {
    fn default() -> Self {
        Self::new(10_000)
    }
}

impl MultiConsoleCoordinator {
    pub fn new(heartbeat_timeout_ms: u64) -> Self {
        Self {
            channels: Vec::new(),
            consoles: BTreeMap::new(),
            heartbeat_timeout_ms: heartbeat_timeout_ms.max(1000),
            sync_log: Vec::new(),
        }
    }

    pub fn add_channel(&mut self, channel: ChannelDescriptor) -> Result<(), SoftkeyPageBankError> {
        if self
            .channels
            .iter()
            .any(|c| c.channel_id == channel.channel_id)
        {
            return Err(SoftkeyPageBankError::DuplicateChannelId(channel.channel_id));
        }
        self.channels.push(channel);
        self.channels.sort_by_key(|c| (c.order_index, c.channel_id));
        Ok(())
    }

    pub fn register_console(
        &mut self,
        console: ConsoleInstance,
    ) -> Result<(), SoftkeyPageBankError> {
        if self.consoles.contains_key(&console.console_id) {
            return Err(SoftkeyPageBankError::DuplicateConsoleId(console.console_id));
        }
        self.consoles.insert(console.console_id, console);
        Ok(())
    }

    pub fn unregister_console(&mut self, console_id: u32) -> Option<ConsoleInstance> {
        self.consoles.remove(&console_id)
    }

    pub fn heartbeat(&mut self, console_id: u32, now_ms: u64) -> Result<(), SoftkeyPageBankError> {
        let console = self
            .consoles
            .get_mut(&console_id)
            .ok_or(SoftkeyPageBankError::ConsoleNotFound(console_id))?;
        console.last_heartbeat_ms = now_ms;
        console.connected = true;
        Ok(())
    }

    pub fn mark_stale_consoles(&mut self, now_ms: u64) -> Vec<FocusSyncEvent> {
        let mut events = Vec::new();
        for console in self.consoles.values_mut() {
            if console.connected
                && now_ms.saturating_sub(console.last_heartbeat_ms) > self.heartbeat_timeout_ms
            {
                console.connected = false;
                let event = FocusSyncEvent {
                    source_console_id: console.console_id,
                    sync_group_id: console.sync_group_id,
                    target_console_id: console.console_id,
                    kind: FocusSyncEventKind::ConsoleMarkedOffline,
                    channel_id: console.focused_channel_id,
                    new_bank_offset: Some(console.bank_state.bank_offset),
                    new_page_id: console.page_set.active_page_id,
                    timestamp_ms: now_ms,
                };
                events.push(event.clone());
                self.sync_log.push(event);
            }
        }
        events
    }

    pub fn reconnect_console(
        &mut self,
        console_id: u32,
        now_ms: u64,
    ) -> Result<Vec<FeedbackPacket>, SoftkeyPageBankError> {
        let console = self
            .consoles
            .get_mut(&console_id)
            .ok_or(SoftkeyPageBankError::ConsoleNotFound(console_id))?;
        console.connected = true;
        console.last_heartbeat_ms = now_ms;
        console.stage_surface_feedback(&self.channels);
        let mut packets = console.feedback.force_full_refresh(now_ms);
        let extra = console.feedback.flush(now_ms);
        packets.extend(extra);
        let event = FocusSyncEvent {
            source_console_id: console_id,
            sync_group_id: console.sync_group_id,
            target_console_id: console_id,
            kind: FocusSyncEventKind::ConsoleReconnected,
            channel_id: console.focused_channel_id,
            new_bank_offset: Some(console.bank_state.bank_offset),
            new_page_id: console.page_set.active_page_id,
            timestamp_ms: now_ms,
        };
        self.sync_log.push(event);
        Ok(packets)
    }

    pub fn select_channel_from_console(
        &mut self,
        source_console_id: u32,
        channel_id: u64,
        now_ms: u64,
    ) -> Result<Vec<FocusSyncEvent>, SoftkeyPageBankError> {
        if !self.channels.iter().any(|c| c.channel_id == channel_id) {
            return Err(SoftkeyPageBankError::ChannelNotFound(channel_id));
        }
        let (group_id, connected) = {
            let source = self
                .consoles
                .get(&source_console_id)
                .ok_or(SoftkeyPageBankError::ConsoleNotFound(source_console_id))?;
            (source.sync_group_id, source.connected)
        };
        if !connected {
            return Err(SoftkeyPageBankError::ConsoleOffline(source_console_id));
        }
        for ch in &mut self.channels {
            ch.selected = ch.channel_id == channel_id;
        }
        let mut events = Vec::new();
        let peer_ids: Vec<u32> = self.consoles.keys().copied().collect();
        for cid in peer_ids {
            let console = match self.consoles.get_mut(&cid) {
                Some(c) => c,
                None => continue,
            };
            if !console.connected {
                continue;
            }
            if cid == source_console_id {
                console.focused_channel_id = Some(channel_id);
                if matches!(
                    console.focus_scope,
                    FocusSyncScope::BankFollowsSelectedTrack
                        | FocusSyncScope::BidirectionalLocked
                        | FocusSyncScope::GroupLinked
                ) {
                    let _ = console.bank_state.navigate(
                        &self.channels,
                        BankNavigationMode::FollowChannel(channel_id),
                    );
                }
                continue;
            }
            if console.sync_group_id != group_id {
                continue;
            }
            match console.focus_scope {
                FocusSyncScope::Independent => {}
                FocusSyncScope::SelectedTrackFollowsBank => {
                    console.focused_channel_id = Some(channel_id);
                    let ev = FocusSyncEvent {
                        source_console_id,
                        sync_group_id: group_id,
                        target_console_id: cid,
                        kind: FocusSyncEventKind::ChannelFocusPropagated,
                        channel_id: Some(channel_id),
                        new_bank_offset: None,
                        new_page_id: None,
                        timestamp_ms: now_ms,
                    };
                    events.push(ev.clone());
                    self.sync_log.push(ev);
                }
                FocusSyncScope::BankFollowsSelectedTrack
                | FocusSyncScope::BidirectionalLocked
                | FocusSyncScope::GroupLinked => {
                    console.focused_channel_id = Some(channel_id);
                    let new_offset = console
                        .bank_state
                        .navigate(
                            &self.channels,
                            BankNavigationMode::FollowChannel(channel_id),
                        )
                        .ok();
                    let ev = FocusSyncEvent {
                        source_console_id,
                        sync_group_id: group_id,
                        target_console_id: cid,
                        kind: FocusSyncEventKind::ChannelFocusPropagated,
                        channel_id: Some(channel_id),
                        new_bank_offset: new_offset,
                        new_page_id: None,
                        timestamp_ms: now_ms,
                    };
                    events.push(ev.clone());
                    self.sync_log.push(ev);
                }
            }
        }
        Ok(events)
    }

    pub fn bank_navigate_console(
        &mut self,
        source_console_id: u32,
        mode: BankNavigationMode,
        now_ms: u64,
    ) -> Result<Vec<FocusSyncEvent>, SoftkeyPageBankError> {
        let (group_id, new_offset) = {
            let source = self
                .consoles
                .get_mut(&source_console_id)
                .ok_or(SoftkeyPageBankError::ConsoleNotFound(source_console_id))?;
            if !source.connected {
                return Err(SoftkeyPageBankError::ConsoleOffline(source_console_id));
            }
            let offset = source.bank_state.navigate(&self.channels, mode)?;
            (source.sync_group_id, offset)
        };
        let mut events = Vec::new();
        let peer_ids: Vec<u32> = self.consoles.keys().copied().collect();
        for cid in peer_ids {
            if cid == source_console_id {
                continue;
            }
            let console = match self.consoles.get_mut(&cid) {
                Some(c) => c,
                None => continue,
            };
            if !console.connected || console.sync_group_id != group_id {
                continue;
            }
            if matches!(
                console.focus_scope,
                FocusSyncScope::BidirectionalLocked | FocusSyncScope::GroupLinked
            ) {
                let target_offset = console
                    .bank_state
                    .navigate(&self.channels, BankNavigationMode::JumpToOffset(new_offset))
                    .ok();
                let ev = FocusSyncEvent {
                    source_console_id,
                    sync_group_id: group_id,
                    target_console_id: cid,
                    kind: FocusSyncEventKind::BankOffsetPropagated,
                    channel_id: console.focused_channel_id,
                    new_bank_offset: target_offset,
                    new_page_id: None,
                    timestamp_ms: now_ms,
                };
                events.push(ev.clone());
                self.sync_log.push(ev);
            }
        }
        Ok(events)
    }

    pub fn switch_page_on_console(
        &mut self,
        source_console_id: u32,
        page_id: u32,
        sync_group: bool,
        now_ms: u64,
    ) -> Result<Vec<FocusSyncEvent>, SoftkeyPageBankError> {
        let group_id = {
            let source = self
                .consoles
                .get_mut(&source_console_id)
                .ok_or(SoftkeyPageBankError::ConsoleNotFound(source_console_id))?;
            if !source.connected {
                return Err(SoftkeyPageBankError::ConsoleOffline(source_console_id));
            }
            source.page_set.jump_to_page(page_id)?;
            source.sync_group_id
        };
        let mut events = Vec::new();
        if sync_group {
            let peer_ids: Vec<u32> = self.consoles.keys().copied().collect();
            for cid in peer_ids {
                if cid == source_console_id {
                    continue;
                }
                let console = match self.consoles.get_mut(&cid) {
                    Some(c) => c,
                    None => continue,
                };
                if !console.connected || console.sync_group_id != group_id {
                    continue;
                }
                if console.page_set.pages.contains_key(&page_id) && !console.page_set.page_locked {
                    let _ = console.page_set.jump_to_page(page_id);
                    let ev = FocusSyncEvent {
                        source_console_id,
                        sync_group_id: group_id,
                        target_console_id: cid,
                        kind: FocusSyncEventKind::PagePropagated,
                        channel_id: console.focused_channel_id,
                        new_bank_offset: None,
                        new_page_id: Some(page_id),
                        timestamp_ms: now_ms,
                    };
                    events.push(ev.clone());
                    self.sync_log.push(ev);
                }
            }
        }
        Ok(events)
    }

    pub fn flush_console_feedback(
        &mut self,
        console_id: u32,
        now_ms: u64,
    ) -> Result<Vec<FeedbackPacket>, SoftkeyPageBankError> {
        let console = self
            .consoles
            .get_mut(&console_id)
            .ok_or(SoftkeyPageBankError::ConsoleNotFound(console_id))?;
        if !console.connected {
            return Err(SoftkeyPageBankError::ConsoleOffline(console_id));
        }
        console.stage_surface_feedback(&self.channels);
        Ok(console.feedback.flush(now_ms))
    }

    pub fn flush_all_feedback(&mut self, now_ms: u64) -> BTreeMap<u32, Vec<FeedbackPacket>> {
        let mut out = BTreeMap::new();
        for (cid, console) in &mut self.consoles {
            if !console.connected {
                continue;
            }
            console.stage_surface_feedback(&self.channels);
            let packets = console.feedback.flush(now_ms);
            if !packets.is_empty() {
                out.insert(*cid, packets);
            }
        }
        out
    }

    pub fn detect_focus_drift(&self) -> BTreeSet<u32> {
        let mut group_focus: BTreeMap<u32, BTreeSet<Option<u64>>> = BTreeMap::new();
        for console in self.consoles.values() {
            if !console.connected || console.focus_scope == FocusSyncScope::Independent {
                continue;
            }
            group_focus
                .entry(console.sync_group_id)
                .or_default()
                .insert(console.focused_channel_id);
        }
        group_focus
            .into_iter()
            .filter_map(|(gid, set)| if set.len() > 1 { Some(gid) } else { None })
            .collect()
    }

    pub fn diagnostic_snapshot(&self) -> CoordinatorSnapshot {
        let mut connected_consoles = 0usize;
        let mut total_emitted_packets = 0u64;
        let mut total_suppressed_unchanged = 0u64;
        let mut total_coalesced_updates = 0u64;
        let mut active_bank_offsets = BTreeMap::new();
        let mut active_pages = BTreeMap::new();
        let mut focused_channels = BTreeMap::new();
        for (cid, console) in &self.consoles {
            if console.connected {
                connected_consoles += 1;
            }
            total_emitted_packets += console.feedback.metrics.emitted_packets;
            total_suppressed_unchanged += console.feedback.metrics.suppressed_unchanged;
            total_coalesced_updates += console.feedback.metrics.coalesced_updates;
            active_bank_offsets.insert(*cid, console.bank_state.bank_offset);
            active_pages.insert(*cid, console.page_set.active_page_id);
            focused_channels.insert(*cid, console.focused_channel_id);
        }
        CoordinatorSnapshot {
            total_consoles: self.consoles.len(),
            connected_consoles,
            total_channels: self.channels.len(),
            total_emitted_packets,
            total_suppressed_unchanged,
            total_coalesced_updates,
            active_bank_offsets,
            active_pages,
            focused_channels,
            focus_drift_groups: self.detect_focus_drift(),
        }
    }
}

pub fn build_standard_eucon_page_set(
    model: HardwareSurfaceModel,
) -> Result<SoftkeyPageSet, SoftkeyPageBankError> {
    let (rows, cols) = model.default_softkey_grid();
    let mut set = SoftkeyPageSet::new();

    let mut transport =
        SoftkeyPageLayout::new(1, "走带主控", SoftkeyPageCategory::Transport, rows, cols)?
            .with_protocol_mask(
                ConsoleProtocol::EuCon.mask_bit() | ConsoleProtocol::HybridBridge.mask_bit(),
            );
    transport.add_slot(
        SoftkeySlotBinding::new(
            1,
            SoftkeyZone::TransportWing,
            0,
            0,
            "播放",
            "开始或恢复播放",
            SoftkeyAction::TransportPlay,
        )
        .with_trigger_mode(SoftkeyTriggerMode::Toggle)
        .with_colors(RgbColor::green(), RgbColor::dim_gray()),
    )?;
    if cols >= 2 {
        transport.add_slot(
            SoftkeySlotBinding::new(
                2,
                SoftkeyZone::TransportWing,
                0,
                1,
                "停止",
                "停止走带并复位",
                SoftkeyAction::TransportStop,
            )
            .with_colors(RgbColor::white(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 3 {
        transport.add_slot(
            SoftkeySlotBinding::new(
                3,
                SoftkeyZone::TransportWing,
                0,
                2,
                "录音",
                "触发总录音状态",
                SoftkeyAction::TransportRecord,
            )
            .with_trigger_mode(SoftkeyTriggerMode::Toggle)
            .with_colors(RgbColor::red(), RgbColor::dim_gray())
            .with_led_modes(LedColorMode::Pulse, LedColorMode::Solid),
        )?;
    }
    if cols >= 4 {
        transport.add_slot(
            SoftkeySlotBinding::new(
                4,
                SoftkeyZone::TransportWing,
                0,
                3,
                "循环",
                "开关区间循环",
                SoftkeyAction::TransportLoop,
            )
            .with_trigger_mode(SoftkeyTriggerMode::Toggle)
            .with_colors(RgbColor::amber(), RgbColor::dim_gray()),
        )?;
    }
    if rows >= 2 && cols >= 4 {
        transport.add_slot(SoftkeySlotBinding::new(
            11,
            SoftkeyZone::TopStrip,
            1,
            0,
            "左翻组",
            "向左翻动通道组",
            SoftkeyAction::BankLeft,
        ))?;
        transport.add_slot(SoftkeySlotBinding::new(
            12,
            SoftkeyZone::TopStrip,
            1,
            1,
            "右翻组",
            "向右翻动通道组",
            SoftkeyAction::BankRight,
        ))?;
        transport.add_slot(SoftkeySlotBinding::new(
            13,
            SoftkeyZone::TopStrip,
            1,
            2,
            "上页",
            "切换至上一软键页",
            SoftkeyAction::PagePrev,
        ))?;
        transport.add_slot(SoftkeySlotBinding::new(
            14,
            SoftkeyZone::TopStrip,
            1,
            3,
            "下页",
            "切换至下一软键页",
            SoftkeyAction::PageNext,
        ))?;
    }
    set.add_page(transport)?;

    let mut mixer =
        SoftkeyPageLayout::new(2, "混音控制", SoftkeyPageCategory::MixerView, rows, cols)?
            .with_inherit_from(1)
            .with_protocol_mask(
                ConsoleProtocol::EuCon.mask_bit() | ConsoleProtocol::HybridBridge.mask_bit(),
            );
    mixer.add_slot(
        SoftkeySlotBinding::new(
            21,
            SoftkeyZone::BottomStrip,
            0,
            0,
            "静音",
            "切换焦点轨道静音",
            SoftkeyAction::ToggleMuteFocused,
        )
        .with_trigger_mode(SoftkeyTriggerMode::Toggle)
        .with_colors(RgbColor::amber(), RgbColor::dim_gray()),
    )?;
    if cols >= 2 {
        mixer.add_slot(
            SoftkeySlotBinding::new(
                22,
                SoftkeyZone::BottomStrip,
                0,
                1,
                "独奏",
                "切换焦点轨道独奏",
                SoftkeyAction::ToggleSoloFocused,
            )
            .with_trigger_mode(SoftkeyTriggerMode::Toggle)
            .with_colors(RgbColor::cyan(), RgbColor::dim_gray())
            .with_led_modes(LedColorMode::FastBlink, LedColorMode::Solid),
        )?;
    }
    if cols >= 3 {
        mixer.add_slot(
            SoftkeySlotBinding::new(
                23,
                SoftkeyZone::BottomStrip,
                0,
                2,
                "预录",
                "切换焦点轨道预录",
                SoftkeyAction::ToggleArmFocused,
            )
            .with_trigger_mode(SoftkeyTriggerMode::Toggle)
            .with_colors(RgbColor::red(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 4 {
        mixer.add_slot(
            SoftkeySlotBinding::new(
                24,
                SoftkeyZone::BottomStrip,
                0,
                3,
                "锁条带",
                "锁定首条带通道",
                SoftkeyAction::ToggleStripLock { strip_index: 0 },
            )
            .with_trigger_mode(SoftkeyTriggerMode::Toggle)
            .with_colors(RgbColor::magenta(), RgbColor::dim_gray()),
        )?;
    }
    set.add_page(mixer)?;

    let mut automation =
        SoftkeyPageLayout::new(3, "自动化模式", SoftkeyPageCategory::Automation, rows, cols)?
            .with_protocol_mask(
                ConsoleProtocol::EuCon.mask_bit() | ConsoleProtocol::HybridBridge.mask_bit(),
            );
    automation.add_slot(
        SoftkeySlotBinding::new(
            31,
            SoftkeyZone::LeftSide,
            0,
            0,
            "读取",
            "自动化读取模式",
            SoftkeyAction::SetAutomationMode { mode_code: 1 },
        )
        .with_radio_group(1)
        .with_colors(RgbColor::green(), RgbColor::dim_gray()),
    )?;
    if cols >= 2 {
        automation.add_slot(
            SoftkeySlotBinding::new(
                32,
                SoftkeyZone::LeftSide,
                0,
                1,
                "触控",
                "自动化触控模式",
                SoftkeyAction::SetAutomationMode { mode_code: 2 },
            )
            .with_radio_group(1)
            .with_colors(RgbColor::amber(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 3 {
        automation.add_slot(
            SoftkeySlotBinding::new(
                33,
                SoftkeyZone::LeftSide,
                0,
                2,
                "锁存",
                "自动化锁存模式",
                SoftkeyAction::SetAutomationMode { mode_code: 3 },
            )
            .with_radio_group(1)
            .with_colors(RgbColor::red(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 4 {
        automation.add_slot(
            SoftkeySlotBinding::new(
                34,
                SoftkeyZone::LeftSide,
                0,
                3,
                "写入",
                "自动化写入模式",
                SoftkeyAction::SetAutomationMode { mode_code: 4 },
            )
            .with_radio_group(1)
            .with_colors(RgbColor::magenta(), RgbColor::dim_gray()),
        )?;
    }
    set.add_page(automation)?;

    Ok(set)
}

pub fn build_standard_osc_page_set(
    model: HardwareSurfaceModel,
) -> Result<SoftkeyPageSet, SoftkeyPageBankError> {
    let (rows, cols) = model.default_softkey_grid();
    let mut set = SoftkeyPageSet::new();

    let mut osc_main = SoftkeyPageLayout::new(
        101,
        "OSC 走带页",
        SoftkeyPageCategory::Transport,
        rows,
        cols,
    )?
    .with_protocol_mask(
        ConsoleProtocol::OscUdp.mask_bit()
            | ConsoleProtocol::OscTcp.mask_bit()
            | ConsoleProtocol::HybridBridge.mask_bit(),
    );
    osc_main.add_slot(
        SoftkeySlotBinding::new(
            1,
            SoftkeyZone::FocusOverlay,
            0,
            0,
            "播放",
            "OSC 播放命令",
            SoftkeyAction::OscAddressTrigger {
                address: "/daw/transport/play".to_string(),
                arg_value: 1,
            },
        )
        .with_trigger_mode(SoftkeyTriggerMode::Toggle)
        .with_colors(RgbColor::green(), RgbColor::dim_gray()),
    )?;
    if cols >= 2 {
        osc_main.add_slot(
            SoftkeySlotBinding::new(
                2,
                SoftkeyZone::FocusOverlay,
                0,
                1,
                "停止",
                "OSC 停止命令",
                SoftkeyAction::OscAddressTrigger {
                    address: "/daw/transport/stop".to_string(),
                    arg_value: 1,
                },
            )
            .with_colors(RgbColor::white(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 3 {
        osc_main.add_slot(
            SoftkeySlotBinding::new(
                3,
                SoftkeyZone::FocusOverlay,
                0,
                2,
                "左翻组",
                "OSC 通道组左移",
                SoftkeyAction::OscAddressTrigger {
                    address: "/daw/bank/prev".to_string(),
                    arg_value: 1,
                },
            )
            .with_colors(RgbColor::blue(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 4 {
        osc_main.add_slot(
            SoftkeySlotBinding::new(
                4,
                SoftkeyZone::FocusOverlay,
                0,
                3,
                "右翻组",
                "OSC 通道组右移",
                SoftkeyAction::OscAddressTrigger {
                    address: "/daw/bank/next".to_string(),
                    arg_value: 1,
                },
            )
            .with_colors(RgbColor::blue(), RgbColor::dim_gray()),
        )?;
    }
    set.add_page(osc_main)?;

    let mut markers =
        SoftkeyPageLayout::new(102, "OSC 标记页", SoftkeyPageCategory::Markers, rows, cols)?
            .with_protocol_mask(
                ConsoleProtocol::OscUdp.mask_bit()
                    | ConsoleProtocol::OscTcp.mask_bit()
                    | ConsoleProtocol::HybridBridge.mask_bit(),
            );
    markers.add_slot(
        SoftkeySlotBinding::new(
            11,
            SoftkeyZone::RightSide,
            0,
            0,
            "前奏",
            "跳转至标记 1",
            SoftkeyAction::JumpToMarker { marker_id: 1 },
        )
        .with_colors(RgbColor::cyan(), RgbColor::dim_gray()),
    )?;
    if cols >= 2 {
        markers.add_slot(
            SoftkeySlotBinding::new(
                12,
                SoftkeyZone::RightSide,
                0,
                1,
                "主歌",
                "跳转至标记 2",
                SoftkeyAction::JumpToMarker { marker_id: 2 },
            )
            .with_colors(RgbColor::cyan(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 3 {
        markers.add_slot(
            SoftkeySlotBinding::new(
                13,
                SoftkeyZone::RightSide,
                0,
                2,
                "副歌",
                "跳转至标记 3",
                SoftkeyAction::JumpToMarker { marker_id: 3 },
            )
            .with_colors(RgbColor::amber(), RgbColor::dim_gray()),
        )?;
    }
    if cols >= 4 {
        markers.add_slot(
            SoftkeySlotBinding::new(
                14,
                SoftkeyZone::RightSide,
                0,
                3,
                "尾奏",
                "跳转至标记 4",
                SoftkeyAction::JumpToMarker { marker_id: 4 },
            )
            .with_colors(RgbColor::magenta(), RgbColor::dim_gray()),
        )?;
    }
    set.add_page(markers)?;

    Ok(set)
}

#[cfg(test)]
mod tests;
