use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const KEYMAP_MATRIX_SCHEMA_VERSION: u32 = 1;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MatrixScope {
    #[default]
    Global,
    Transport,
    Browser,
    Timeline,
    PianoRoll,
    Mixer,
    Inspector,
    Modal,
    Notation,
}

impl MatrixScope {
    pub const ALL: [Self; 9] = [
        Self::Global,
        Self::Transport,
        Self::Browser,
        Self::Timeline,
        Self::PianoRoll,
        Self::Mixer,
        Self::Inspector,
        Self::Modal,
        Self::Notation,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Transport => "走带控制",
            Self::Browser => "素材浏览器",
            Self::Timeline => "时间轴",
            Self::PianoRoll => "钢琴卷帘",
            Self::Mixer => "混音台",
            Self::Inspector => "检查器",
            Self::Modal => "模态弹窗",
            Self::Notation => "乐谱视图",
        }
    }

    pub const fn is_global(self) -> bool {
        matches!(self, Self::Global)
    }

    pub const fn is_modal(self) -> bool {
        matches!(self, Self::Modal)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct MatrixModifiers {
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl MatrixModifiers {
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

    pub const ALL: Self = Self {
        primary: true,
        shift: true,
        alt: true,
    };

    pub const fn is_empty(self) -> bool {
        !self.primary && !self.shift && !self.alt
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixKeyCode {
    Space,
    Escape,
    Delete,
    Backspace,
    Enter,
    Tab,
    Insert,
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
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadEnter,
    NumpadMultiply,
    NumpadAdd,
    NumpadSubtract,
    NumpadDivide,
    NumpadDecimal,
    Backquote,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Comma,
    Period,
    Slash,
    Plus,
    Question,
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

impl MatrixKeyCode {
    pub const fn display_label_zh(self) -> &'static str {
        match self {
            Self::Space => "空格",
            Self::Escape => "Esc",
            Self::Delete => "Delete",
            Self::Backspace => "Backspace",
            Self::Enter => "Enter",
            Self::Tab => "Tab",
            Self::Insert => "Insert",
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
            Self::Numpad0 => "小键盘 0",
            Self::Numpad1 => "小键盘 1",
            Self::Numpad2 => "小键盘 2",
            Self::Numpad3 => "小键盘 3",
            Self::Numpad4 => "小键盘 4",
            Self::Numpad5 => "小键盘 5",
            Self::Numpad6 => "小键盘 6",
            Self::Numpad7 => "小键盘 7",
            Self::Numpad8 => "小键盘 8",
            Self::Numpad9 => "小键盘 9",
            Self::NumpadEnter => "小键盘 Enter",
            Self::NumpadMultiply => "小键盘 *",
            Self::NumpadAdd => "小键盘 +",
            Self::NumpadSubtract => "小键盘 -",
            Self::NumpadDivide => "小键盘 /",
            Self::NumpadDecimal => "小键盘 .",
            Self::Backquote => "`",
            Self::Minus => "-",
            Self::Equal => "=",
            Self::BracketLeft => "[",
            Self::BracketRight => "]",
            Self::Backslash => "\\",
            Self::Semicolon => ";",
            Self::Quote => "'",
            Self::Comma => ",",
            Self::Period => ".",
            Self::Slash => "/",
            Self::Plus => "+",
            Self::Question => "?",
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
pub struct MatrixKeyChord {
    pub key: MatrixKeyCode,
    #[serde(default)]
    pub modifiers: MatrixModifiers,
}

impl MatrixKeyChord {
    pub const fn new(key: MatrixKeyCode, modifiers: MatrixModifiers) -> Self {
        Self { key, modifiers }
    }

    pub const fn bare(key: MatrixKeyCode) -> Self {
        Self {
            key,
            modifiers: MatrixModifiers::NONE,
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
        parts.push(self.key.display_label_zh());
        parts.join("+")
    }
}

impl fmt::Display for MatrixKeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_text())
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MatrixPresetId {
    #[default]
    Standard,
    AbletonStyle,
    LogicStyle,
    ProToolsStyle,
}

impl MatrixPresetId {
    pub const ALL: [Self; 4] = [
        Self::Standard,
        Self::AbletonStyle,
        Self::LogicStyle,
        Self::ProToolsStyle,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Standard => "标准默认方案",
            Self::AbletonStyle => "现场编曲习惯",
            Self::LogicStyle => "编曲录音习惯",
            Self::ProToolsStyle => "传统缩混习惯",
        }
    }

    pub const fn description_zh(self) -> &'static str {
        match self {
            Self::Standard => "均衡覆盖编曲、混音与全键盘导航的标准默认键位方案",
            Self::AbletonStyle => "面向现场编曲与快速剪辑的零冲突键位方案",
            Self::LogicStyle => "面向编曲创作与多轨录音的零冲突键位方案",
            Self::ProToolsStyle => "面向专业缩混与小键盘走带控制的零冲突键位方案",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixCommandId {
    Undo,
    Redo,
    OpenCommandPalette,
    OpenShortcutCheatsheet,
    OpenProject,
    SaveProject,
    ImportMidi,
    ImportAudio,
    ExportWav,
    RenameSelection,
    DeleteSelection,
    ToggleWorkspaceViewMode,
    ToggleMetronome,
    TogglePlayStop,
    StopTransport,
    ToggleRecord,
    ToggleLoop,
    ReturnToZero,
    TapTempo,
    JumpPreviousMarker,
    JumpNextMarker,
    TogglePreRoll,
    FocusBrowserSearch,
    PreviewSelectedAsset,
    InsertSelectedAsset,
    ToggleFavoriteAsset,
    SplitAtPlayhead,
    DuplicateSelection,
    ToggleAutomationOverlay,
    ToggleAutomationLaneVisibility,
    ToggleSnapGrid,
    QuantizeSelection,
    ZoomInHorizontal,
    ZoomOutHorizontal,
    ZoomFitProject,
    AddAudioTrack,
    AddMidiTrack,
    MuteSelectedClip,
    ToggleToolSelector,
    QuantizeNotes,
    TransposeUpSemitone,
    TransposeDownSemitone,
    TransposeUpOctave,
    TransposeDownOctave,
    ToggleNoteVelocityLane,
    LegatoSelectedNotes,
    ToggleTrackMute,
    ToggleTrackSolo,
    ToggleTrackRecordArm,
    ToggleMixerSendView,
    ResetSelectedFader,
    ToggleControlRoomDim,
    ToggleInspectorPanel,
    FocusInspectorName,
    ResetInspectorParameter,
    ConfirmModalAction,
    DismissModalDialog,
    NextModalStep,
    ToggleNotationOverlay,
    InsertQuarterNote,
    InsertEighthNote,
    ToggleRestMode,
    FlipStemDirection,
}

impl MatrixCommandId {
    pub const ALL: &'static [Self] = &[
        Self::Undo,
        Self::Redo,
        Self::OpenCommandPalette,
        Self::OpenShortcutCheatsheet,
        Self::OpenProject,
        Self::SaveProject,
        Self::ImportMidi,
        Self::ImportAudio,
        Self::ExportWav,
        Self::RenameSelection,
        Self::DeleteSelection,
        Self::ToggleWorkspaceViewMode,
        Self::ToggleMetronome,
        Self::TogglePlayStop,
        Self::StopTransport,
        Self::ToggleRecord,
        Self::ToggleLoop,
        Self::ReturnToZero,
        Self::TapTempo,
        Self::JumpPreviousMarker,
        Self::JumpNextMarker,
        Self::TogglePreRoll,
        Self::FocusBrowserSearch,
        Self::PreviewSelectedAsset,
        Self::InsertSelectedAsset,
        Self::ToggleFavoriteAsset,
        Self::SplitAtPlayhead,
        Self::DuplicateSelection,
        Self::ToggleAutomationOverlay,
        Self::ToggleAutomationLaneVisibility,
        Self::ToggleSnapGrid,
        Self::QuantizeSelection,
        Self::ZoomInHorizontal,
        Self::ZoomOutHorizontal,
        Self::ZoomFitProject,
        Self::AddAudioTrack,
        Self::AddMidiTrack,
        Self::MuteSelectedClip,
        Self::ToggleToolSelector,
        Self::QuantizeNotes,
        Self::TransposeUpSemitone,
        Self::TransposeDownSemitone,
        Self::TransposeUpOctave,
        Self::TransposeDownOctave,
        Self::ToggleNoteVelocityLane,
        Self::LegatoSelectedNotes,
        Self::ToggleTrackMute,
        Self::ToggleTrackSolo,
        Self::ToggleTrackRecordArm,
        Self::ToggleMixerSendView,
        Self::ResetSelectedFader,
        Self::ToggleControlRoomDim,
        Self::ToggleInspectorPanel,
        Self::FocusInspectorName,
        Self::ResetInspectorParameter,
        Self::ConfirmModalAction,
        Self::DismissModalDialog,
        Self::NextModalStep,
        Self::ToggleNotationOverlay,
        Self::InsertQuarterNote,
        Self::InsertEighthNote,
        Self::ToggleRestMode,
        Self::FlipStemDirection,
    ];

    pub const fn default_scope(self) -> MatrixScope {
        match self {
            Self::Undo
            | Self::Redo
            | Self::OpenCommandPalette
            | Self::OpenShortcutCheatsheet
            | Self::OpenProject
            | Self::SaveProject
            | Self::ImportMidi
            | Self::ImportAudio
            | Self::ExportWav
            | Self::RenameSelection
            | Self::DeleteSelection
            | Self::ToggleWorkspaceViewMode
            | Self::ToggleMetronome => MatrixScope::Global,
            Self::TogglePlayStop
            | Self::StopTransport
            | Self::ToggleRecord
            | Self::ToggleLoop
            | Self::ReturnToZero
            | Self::TapTempo
            | Self::JumpPreviousMarker
            | Self::JumpNextMarker
            | Self::TogglePreRoll => MatrixScope::Transport,
            Self::FocusBrowserSearch
            | Self::PreviewSelectedAsset
            | Self::InsertSelectedAsset
            | Self::ToggleFavoriteAsset => MatrixScope::Browser,
            Self::SplitAtPlayhead
            | Self::DuplicateSelection
            | Self::ToggleAutomationOverlay
            | Self::ToggleAutomationLaneVisibility
            | Self::ToggleSnapGrid
            | Self::QuantizeSelection
            | Self::ZoomInHorizontal
            | Self::ZoomOutHorizontal
            | Self::ZoomFitProject
            | Self::AddAudioTrack
            | Self::AddMidiTrack
            | Self::MuteSelectedClip
            | Self::ToggleToolSelector => MatrixScope::Timeline,
            Self::QuantizeNotes
            | Self::TransposeUpSemitone
            | Self::TransposeDownSemitone
            | Self::TransposeUpOctave
            | Self::TransposeDownOctave
            | Self::ToggleNoteVelocityLane
            | Self::LegatoSelectedNotes => MatrixScope::PianoRoll,
            Self::ToggleTrackMute
            | Self::ToggleTrackSolo
            | Self::ToggleTrackRecordArm
            | Self::ToggleMixerSendView
            | Self::ResetSelectedFader
            | Self::ToggleControlRoomDim => MatrixScope::Mixer,
            Self::ToggleInspectorPanel
            | Self::FocusInspectorName
            | Self::ResetInspectorParameter => MatrixScope::Inspector,
            Self::ConfirmModalAction | Self::DismissModalDialog | Self::NextModalStep => {
                MatrixScope::Modal
            }
            Self::ToggleNotationOverlay
            | Self::InsertQuarterNote
            | Self::InsertEighthNote
            | Self::ToggleRestMode
            | Self::FlipStemDirection => MatrixScope::Notation,
        }
    }

    pub const fn title_zh(self) -> &'static str {
        match self {
            Self::Undo => "撤销上一步操作",
            Self::Redo => "重做操作",
            Self::OpenCommandPalette => "打开命令面板",
            Self::OpenShortcutCheatsheet => "打开快捷键速查表",
            Self::OpenProject => "打开工程",
            Self::SaveProject => "保存工程",
            Self::ImportMidi => "导入音频乐谱文件",
            Self::ImportAudio => "导入音频素材",
            Self::ExportWav => "导出混音音频",
            Self::RenameSelection => "重命名当前选中项",
            Self::DeleteSelection => "删除当前选中项",
            Self::ToggleWorkspaceViewMode => "切换工作区视图模式",
            Self::ToggleMetronome => "切换节拍器",
            Self::TogglePlayStop => "播放或暂停",
            Self::StopTransport => "停止播放",
            Self::ToggleRecord => "开始或停止录制",
            Self::ToggleLoop => "切换循环播放",
            Self::ReturnToZero => "播放头归零",
            Self::TapTempo => "点按测速",
            Self::JumpPreviousMarker => "跳转至上一个标记",
            Self::JumpNextMarker => "跳转至下一个标记",
            Self::TogglePreRoll => "切换预备拍",
            Self::FocusBrowserSearch => "聚焦浏览器搜索框",
            Self::PreviewSelectedAsset => "试听选中素材",
            Self::InsertSelectedAsset => "插入选中素材到轨道",
            Self::ToggleFavoriteAsset => "收藏或取消收藏素材",
            Self::SplitAtPlayhead => "在播放头处切分片段",
            Self::DuplicateSelection => "复制选中内容",
            Self::ToggleAutomationOverlay => "切换自动化曲线叠层",
            Self::ToggleAutomationLaneVisibility => "展开或收起自动化通道",
            Self::ToggleSnapGrid => "切换网格吸附",
            Self::QuantizeSelection => "量化选中片段",
            Self::ZoomInHorizontal => "水平放大时间轴",
            Self::ZoomOutHorizontal => "水平缩小时间轴",
            Self::ZoomFitProject => "缩放以适配完整工程",
            Self::AddAudioTrack => "新建音频轨道",
            Self::AddMidiTrack => "新建乐器轨道",
            Self::MuteSelectedClip => "静音选中片段",
            Self::ToggleToolSelector => "打开编辑工具选择器",
            Self::QuantizeNotes => "量化选中音符",
            Self::TransposeUpSemitone => "选中音符升半音",
            Self::TransposeDownSemitone => "选中音符降半音",
            Self::TransposeUpOctave => "选中音符升八度",
            Self::TransposeDownOctave => "选中音符降八度",
            Self::ToggleNoteVelocityLane => "切换力度编辑通道",
            Self::LegatoSelectedNotes => "连奏化选中音符",
            Self::ToggleTrackMute => "切换轨道静音",
            Self::ToggleTrackSolo => "切换轨道独奏",
            Self::ToggleTrackRecordArm => "切换轨道录制备战",
            Self::ToggleMixerSendView => "切换混音台发送视图",
            Self::ResetSelectedFader => "重置推子至零分贝",
            Self::ToggleControlRoomDim => "切换监听衰减",
            Self::ToggleInspectorPanel => "展开或收起检查器",
            Self::FocusInspectorName => "聚焦检查器名称编辑框",
            Self::ResetInspectorParameter => "重置当前检查器参数",
            Self::ConfirmModalAction => "确认当前弹窗操作",
            Self::DismissModalDialog => "关闭当前弹窗",
            Self::NextModalStep => "前往弹窗下一步",
            Self::ToggleNotationOverlay => "切换乐谱对照视图",
            Self::InsertQuarterNote => "输入四分音符",
            Self::InsertEighthNote => "输入八分音符",
            Self::ToggleRestMode => "切换休止符输入模式",
            Self::FlipStemDirection => "翻转符干方向",
        }
    }

    pub const fn allows_modal_escape(self) -> bool {
        matches!(self, Self::DismissModalDialog)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixBindingEntry {
    pub command: MatrixCommandId,
    pub scope: MatrixScope,
    pub chord: Option<MatrixKeyChord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReservedKeyKind {
    FocusTraverseForward,
    FocusTraverseBackward,
    RegionJumpForward,
    RegionJumpBackward,
    ModalEscape,
}

impl ReservedKeyKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FocusTraverseForward => "顺序焦点遍历（Tab）",
            Self::FocusTraverseBackward => "逆序焦点遍历（Shift+Tab）",
            Self::RegionJumpForward => "跨工作区正向跳转（F6）",
            Self::RegionJumpBackward => "跨工作区逆向跳转（Shift+F6）",
            Self::ModalEscape => "取消与弹窗退出（Esc）",
        }
    }

    pub const fn guidance_zh(self) -> &'static str {
        match self {
            Self::FocusTraverseForward | Self::FocusTraverseBackward => {
                "该按键为系统无障碍焦点遍历保留键，建议改用带修饰键的组合（如 Ctrl+Tab）"
            }
            Self::RegionJumpForward | Self::RegionJumpBackward => {
                "该按键为工作区区域跳转保留键，建议改用 Alt 或 Ctrl 组合键"
            }
            Self::ModalEscape => "Esc 仅允许用于模态弹窗退出，普通命令请改用其他按键组合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    SameScopeDuplicate,
    GlobalLocalShadowing,
    ReservedAccessibilityKey(ReservedKeyKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSeverity {
    Warning,
    Blocking,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixConflict {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub incoming_command: MatrixCommandId,
    pub incoming_scope: MatrixScope,
    pub existing_command: Option<MatrixCommandId>,
    pub existing_scope: Option<MatrixScope>,
    pub chord: MatrixKeyChord,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolutionStrategy {
    Swap,
    Replace,
    CoexistScoped,
    RejectReserved,
}

impl ConflictResolutionStrategy {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Swap => "交换按键绑定",
            Self::Replace => "替换既有绑定",
            Self::CoexistScoped => "按作用域共存",
            Self::RejectReserved => "拒绝保留键占用",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DeltaOverrideAction {
    Rebind {
        scope: MatrixScope,
        chord: MatrixKeyChord,
    },
    Unbind {
        scope: MatrixScope,
    },
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KeymapMatrixError {
    #[error("无法绑定无障碍保留键 {chord}：{reason}")]
    ReservedKeyBlocked { chord: String, reason: String },
    #[error("按键 {chord} 存在 {count} 处冲突，请显式指定消解策略")]
    ConflictRequiresResolution { chord: String, count: usize },
    #[error("命令「{command}」缺少同作用域交换目标，无法执行交换")]
    SwapRequiresSameScopeTarget { command: String },
    #[error("按键 {chord} 存在同作用域重复冲突，无法按作用域共存")]
    CoexistNotApplicable { chord: String },
    #[error("不支持的键位配置版本 {found}，当前仅支持版本 {supported}")]
    UnknownSchemaVersion { found: u32, supported: u32 },
    #[error("键位配置校验失败，预期摘要 {expected}，实际摘要 {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("键位配置内容无效：{reason}")]
    CorruptedPayload { reason: String },
    #[error("读写键位配置文件「{path}」失败：{reason}")]
    IoError { path: String, reason: String },
}
