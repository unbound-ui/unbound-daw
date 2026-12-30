use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const KEYMAP_SCHEMA_VERSION_V1: u32 = 1;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum KeyScope {
    #[default]
    Global,
    Timeline,
    PianoRoll,
    Mixer,
}

impl KeyScope {
    pub const ALL: [Self; 4] = [Self::Global, Self::Timeline, Self::PianoRoll, Self::Mixer];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Timeline => "时间轴",
            Self::PianoRoll => "钢琴卷帘",
            Self::Mixer => "混音台",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct KeyModifiers {
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl KeyModifiers {
    pub const NONE: Self = Self {
        primary: false,
        shift: false,
        alt: false,
    };

    pub const PRIMARY: Self = Self {
        primary: true,
        shift: false,
        alt: false,
    };

    pub const SHIFT: Self = Self {
        primary: false,
        shift: true,
        alt: false,
    };

    pub const ALT: Self = Self {
        primary: false,
        shift: false,
        alt: true,
    };

    pub const PRIMARY_SHIFT: Self = Self {
        primary: true,
        shift: true,
        alt: false,
    };

    pub const PRIMARY_ALT: Self = Self {
        primary: true,
        shift: false,
        alt: true,
    };

    pub const SHIFT_ALT: Self = Self {
        primary: false,
        shift: true,
        alt: true,
    };

    pub const fn is_empty(self) -> bool {
        !self.primary && !self.shift && !self.alt
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyCode {
    Space,
    Escape,
    Delete,
    Backspace,
    Enter,
    Tab,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    PageUp,
    PageDown,
    Home,
    End,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Question,
    Plus,
    Minus,
    Slash,
    BracketLeft,
    BracketRight,
    Comma,
    Period,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
}

impl KeyCode {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Space => "空格",
            Self::Escape => "Esc",
            Self::Delete => "Delete",
            Self::Backspace => "Backspace",
            Self::Enter => "Enter",
            Self::Tab => "Tab",
            Self::ArrowUp => "上方向键",
            Self::ArrowDown => "下方向键",
            Self::ArrowLeft => "左方向键",
            Self::ArrowRight => "右方向键",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Home => "Home",
            Self::End => "End",
            Self::F1 => "F1",
            Self::F2 => "F2",
            Self::F3 => "F3",
            Self::F4 => "F4",
            Self::F5 => "F5",
            Self::F6 => "F6",
            Self::F7 => "F7",
            Self::F8 => "F8",
            Self::F9 => "F9",
            Self::F10 => "F10",
            Self::F11 => "F11",
            Self::F12 => "F12",
            Self::Question => "?",
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Slash => "/",
            Self::BracketLeft => "[",
            Self::BracketRight => "]",
            Self::Comma => ",",
            Self::Period => ".",
            Self::Digit0 => "0",
            Self::Digit1 => "1",
            Self::Digit2 => "2",
            Self::Digit3 => "3",
            Self::Digit4 => "4",
            Self::Digit5 => "5",
            Self::Digit6 => "6",
            Self::Digit7 => "7",
            Self::Digit8 => "8",
            Self::Digit9 => "9",
            Self::KeyA => "A",
            Self::KeyB => "B",
            Self::KeyC => "C",
            Self::KeyD => "D",
            Self::KeyE => "E",
            Self::KeyF => "F",
            Self::KeyG => "G",
            Self::KeyH => "H",
            Self::KeyI => "I",
            Self::KeyJ => "J",
            Self::KeyK => "K",
            Self::KeyL => "L",
            Self::KeyM => "M",
            Self::KeyN => "N",
            Self::KeyO => "O",
            Self::KeyP => "P",
            Self::KeyQ => "Q",
            Self::KeyR => "R",
            Self::KeyS => "S",
            Self::KeyT => "T",
            Self::KeyU => "U",
            Self::KeyV => "V",
            Self::KeyW => "W",
            Self::KeyX => "X",
            Self::KeyY => "Y",
            Self::KeyZ => "Z",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    pub key: KeyCode,
    #[serde(default)]
    pub modifiers: KeyModifiers,
}

impl KeyChord {
    pub const fn new(key: KeyCode, modifiers: KeyModifiers) -> Self {
        Self { key, modifiers }
    }

    pub const fn bare(key: KeyCode) -> Self {
        Self {
            key,
            modifiers: KeyModifiers::NONE,
        }
    }

    pub fn display_text(self) -> String {
        let mut parts = Vec::with_capacity(4);
        if self.modifiers.primary {
            parts.push("Ctrl");
        }
        if self.modifiers.shift {
            parts.push("Shift");
        }
        if self.modifiers.alt {
            parts.push("Alt");
        }
        parts.push(self.key.display_label());
        parts.join("+")
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_text())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinCommandId {
    TogglePlayStop,
    StopTransport,
    ToggleRecord,
    ToggleLoop,
    Undo,
    Redo,
    OpenCommandPalette,
    OpenShortcutCheatsheet,
    OpenProject,
    SaveProject,
    ImportMidi,
    ImportAudio,
    ExportWav,
    CancelActiveEdit,
    RenameSelection,
    DeleteSelection,
    SplitAtPlayhead,
    DuplicateClip,
    ToggleAutomationOverlay,
    ToggleSnapToGrid,
    ZoomInTimeline,
    ZoomOutTimeline,
    ZoomReset,
    AddMicroFade,
    NormalizeClipName,
    ConsolidateClips,
    QuantizeNotes,
    LegatoNotes,
    TransposeOctaveUp,
    TransposeOctaveDown,
    ToggleScaleHighlight,
    ToggleVelocityLane,
    ToggleTrackMute,
    ToggleTrackSolo,
    ToggleTrackArm,
    ResetFaderZeroDb,
    ToggleMixerSendView,
    CreateGroupBus,
}

impl BuiltinCommandId {
    pub const ALL: [Self; 38] = [
        Self::TogglePlayStop,
        Self::StopTransport,
        Self::ToggleRecord,
        Self::ToggleLoop,
        Self::Undo,
        Self::Redo,
        Self::OpenCommandPalette,
        Self::OpenShortcutCheatsheet,
        Self::OpenProject,
        Self::SaveProject,
        Self::ImportMidi,
        Self::ImportAudio,
        Self::ExportWav,
        Self::CancelActiveEdit,
        Self::RenameSelection,
        Self::DeleteSelection,
        Self::SplitAtPlayhead,
        Self::DuplicateClip,
        Self::ToggleAutomationOverlay,
        Self::ToggleSnapToGrid,
        Self::ZoomInTimeline,
        Self::ZoomOutTimeline,
        Self::ZoomReset,
        Self::AddMicroFade,
        Self::NormalizeClipName,
        Self::ConsolidateClips,
        Self::QuantizeNotes,
        Self::LegatoNotes,
        Self::TransposeOctaveUp,
        Self::TransposeOctaveDown,
        Self::ToggleScaleHighlight,
        Self::ToggleVelocityLane,
        Self::ToggleTrackMute,
        Self::ToggleTrackSolo,
        Self::ToggleTrackArm,
        Self::ResetFaderZeroDb,
        Self::ToggleMixerSendView,
        Self::CreateGroupBus,
    ];

    pub const fn title_zh(self) -> &'static str {
        match self {
            Self::TogglePlayStop => "播放或暂停",
            Self::StopTransport => "停止走带",
            Self::ToggleRecord => "开始或停止录音",
            Self::ToggleLoop => "开关循环区间",
            Self::Undo => "撤销",
            Self::Redo => "重做",
            Self::OpenCommandPalette => "打开命令面板",
            Self::OpenShortcutCheatsheet => "打开快捷键速查表",
            Self::OpenProject => "打开工程",
            Self::SaveProject => "保存工程",
            Self::ImportMidi => "导入乐谱",
            Self::ImportAudio => "导入音频",
            Self::ExportWav => "导出音频",
            Self::CancelActiveEdit => "取消当前操作",
            Self::RenameSelection => "重命名选中项",
            Self::DeleteSelection => "删除选中项",
            Self::SplitAtPlayhead => "在播放头切分片段",
            Self::DuplicateClip => "复制选中片段",
            Self::ToggleAutomationOverlay => "显隐自动化曲线",
            Self::ToggleSnapToGrid => "开关网格吸附",
            Self::ZoomInTimeline => "放大时间轴",
            Self::ZoomOutTimeline => "缩小时间轴",
            Self::ZoomReset => "重置时间轴缩放",
            Self::AddMicroFade => "添加微淡入淡出",
            Self::NormalizeClipName => "规范片段命名",
            Self::ConsolidateClips => "合并选中片段",
            Self::QuantizeNotes => "量化选中音符",
            Self::LegatoNotes => "音符连音对齐",
            Self::TransposeOctaveUp => "升高八度",
            Self::TransposeOctaveDown => "降低八度",
            Self::ToggleScaleHighlight => "开关音阶高亮",
            Self::ToggleVelocityLane => "显隐力度曲线",
            Self::ToggleTrackMute => "切换轨道静音",
            Self::ToggleTrackSolo => "切换轨道独奏",
            Self::ToggleTrackArm => "切换录音预备",
            Self::ResetFaderZeroDb => "推子复位归零",
            Self::ToggleMixerSendView => "切换发送矩阵视图",
            Self::CreateGroupBus => "新建编组总线",
        }
    }

    pub const fn default_scope(self) -> KeyScope {
        match self {
            Self::TogglePlayStop
            | Self::StopTransport
            | Self::ToggleRecord
            | Self::ToggleLoop
            | Self::Undo
            | Self::Redo
            | Self::OpenCommandPalette
            | Self::OpenShortcutCheatsheet
            | Self::OpenProject
            | Self::SaveProject
            | Self::ImportMidi
            | Self::ImportAudio
            | Self::ExportWav
            | Self::CancelActiveEdit
            | Self::RenameSelection
            | Self::DeleteSelection => KeyScope::Global,
            Self::SplitAtPlayhead
            | Self::DuplicateClip
            | Self::ToggleAutomationOverlay
            | Self::ToggleSnapToGrid
            | Self::ZoomInTimeline
            | Self::ZoomOutTimeline
            | Self::ZoomReset
            | Self::AddMicroFade
            | Self::NormalizeClipName
            | Self::ConsolidateClips => KeyScope::Timeline,
            Self::QuantizeNotes
            | Self::LegatoNotes
            | Self::TransposeOctaveUp
            | Self::TransposeOctaveDown
            | Self::ToggleScaleHighlight
            | Self::ToggleVelocityLane => KeyScope::PianoRoll,
            Self::ToggleTrackMute
            | Self::ToggleTrackSolo
            | Self::ToggleTrackArm
            | Self::ResetFaderZeroDb
            | Self::ToggleMixerSendView
            | Self::CreateGroupBus => KeyScope::Mixer,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MacroId(String);

impl MacroId {
    pub fn new(raw: impl Into<String>) -> Result<Self, KeymapError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(KeymapError::EmptyMacroId);
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MacroId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum BindingTarget {
    Builtin(BuiltinCommandId),
    Macro(MacroId),
}

impl BindingTarget {
    pub fn display_title(&self, macros: &[crate::keymap::ActionMacro]) -> String {
        match self {
            Self::Builtin(cmd) => cmd.title_zh().to_string(),
            Self::Macro(id) => macros
                .iter()
                .find(|m| &m.id == id)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("自定义宏 {}", id.as_str())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBindingEntry {
    pub target: BindingTarget,
    pub scope: KeyScope,
    pub chord: Option<KeyChord>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum KeymapPresetId {
    #[default]
    Default,
    ElectronicLive,
    ArrangementRecording,
    TraditionalMixing,
}

impl KeymapPresetId {
    pub const ALL: [Self; 4] = [
        Self::Default,
        Self::ElectronicLive,
        Self::ArrangementRecording,
        Self::TraditionalMixing,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Default => "默认方案",
            Self::ElectronicLive => "电子现场风格",
            Self::ArrangementRecording => "编曲录音风格",
            Self::TraditionalMixing => "传统缩混风格",
        }
    }

    pub const fn description_zh(self) -> &'static str {
        match self {
            Self::Default => "均衡覆盖编曲、卷帘与混音的原生直觉键位",
            Self::ElectronicLive => "贴近现场触发与快速切片循环的电子制作习惯",
            Self::ArrangementRecording => "强化多轨录音、循环与编曲段落编辑效率",
            Self::TraditionalMixing => "适配传统多轨缩混与功能键快捷切换习惯",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyConflict {
    pub existing_target: BindingTarget,
    pub existing_scope: KeyScope,
    pub chord: KeyChord,
    pub same_scope: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolution {
    ReplaceExisting,
    SwapBindings,
    CoexistDifferentScope,
}

#[derive(Debug, Error)]
pub enum KeymapError {
    #[error("存在同作用域快捷键冲突：{chord}（作用域：{scope}）")]
    SameScopeConflict { chord: String, scope: String },
    #[error("宏标识符不能为空")]
    EmptyMacroId,
    #[error("宏名称不能为空")]
    EmptyMacroName,
    #[error("宏步数必须在 {min} 到 {max} 步之间，当前为 {actual} 步")]
    MacroStepCountOutOfRange {
        min: usize,
        max: usize,
        actual: usize,
    },
    #[error("未找到指定动作宏：{0}")]
    MacroNotFound(String),
    #[error("检测到动作宏循环引用：{chain}")]
    MacroCycleDetected { chain: String },
    #[error("动作宏展开步数超过安全上限（最多 {limit} 步）")]
    MacroMaxStepsExceeded { limit: usize },
    #[error("不支持的键位配置版本：{0}")]
    UnsupportedSchemaVersion(u32),
    #[error("键位配置序列化或反序列化失败：{0}")]
    Serialization(String),
    #[error("键位配置读写失败：{0}")]
    Io(String),
}
