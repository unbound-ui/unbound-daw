use unbound_daw_core::id::TrackId;
use unbound_ui::theme::ThemeKind;

pub const fn palette_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

use crate::views::command_palette::copy::{
    COPY_CAT_EDITING, COPY_CAT_HELP, COPY_CAT_PRESETS, COPY_CAT_PROJECT_EXPORT, COPY_CAT_TRACKS,
    COPY_CAT_TRANSPORT, COPY_CAT_VIEW_WORKSPACE, COPY_SCOPE_ALL, COPY_SCOPE_COMMANDS,
    COPY_SCOPE_PRESETS, COPY_SCOPE_TRACKS,
};
use crate::views::shortcuts::ShortcutCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CommandScopeFilter {
    #[default]
    All,
    CommandsOnly,
    TracksOnly,
    PresetsOnly,
}

impl CommandScopeFilter {
    pub const ALL: [Self; 4] = [
        Self::All,
        Self::CommandsOnly,
        Self::TracksOnly,
        Self::PresetsOnly,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => COPY_SCOPE_ALL,
            Self::CommandsOnly => COPY_SCOPE_COMMANDS,
            Self::TracksOnly => COPY_SCOPE_TRACKS,
            Self::PresetsOnly => COPY_SCOPE_PRESETS,
        }
    }

    pub const fn prefix_char(self) -> Option<char> {
        match self {
            Self::All => None,
            Self::CommandsOnly => Some('>'),
            Self::TracksOnly => Some('@'),
            Self::PresetsOnly => Some('#'),
        }
    }

    pub const fn matches_category(self, category: CommandCategory) -> bool {
        match self {
            Self::All => true,
            Self::CommandsOnly => {
                !matches!(category, CommandCategory::Tracks | CommandCategory::Presets)
            }
            Self::TracksOnly => matches!(category, CommandCategory::Tracks),
            Self::PresetsOnly => matches!(category, CommandCategory::Presets),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CommandCategory {
    Transport,
    Editing,
    ViewWorkspace,
    ProjectExport,
    Tracks,
    Presets,
    Help,
}

impl CommandCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Transport => COPY_CAT_TRANSPORT,
            Self::Editing => COPY_CAT_EDITING,
            Self::ViewWorkspace => COPY_CAT_VIEW_WORKSPACE,
            Self::ProjectExport => COPY_CAT_PROJECT_EXPORT,
            Self::Tracks => COPY_CAT_TRACKS,
            Self::Presets => COPY_CAT_PRESETS,
            Self::Help => COPY_CAT_HELP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CheatsheetCategory {
    TransportRecording,
    ArrangeEditing,
    ViewWorkspace,
    ProjectExport,
}

impl CheatsheetCategory {
    pub const ALL: [Self; 4] = [
        Self::TransportRecording,
        Self::ArrangeEditing,
        Self::ViewWorkspace,
        Self::ProjectExport,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::TransportRecording => COPY_CAT_TRANSPORT,
            Self::ArrangeEditing => COPY_CAT_EDITING,
            Self::ViewWorkspace => COPY_CAT_VIEW_WORKSPACE,
            Self::ProjectExport => COPY_CAT_PROJECT_EXPORT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CommandPaletteMode {
    #[default]
    Closed,
    CommandSearch,
    ShortcutCheatsheet,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CommandPaletteTarget {
    Shortcut(ShortcutCommand),
    ToggleTheme,
    ToggleBottomDrawer,
    ToggleRightInspector,
    ToggleTempoTrack,
    OpenPresetBrowser,
    OpenMasteringRack,
    OpenSamplerMatrix,
    OpenPerfExportHud,
    OpenHardwarePrefs,
    OpenProjectArchive,
    OpenAssetRelocator,
    OpenStreamingDelivery,
    OpenCollabProposalReview,
    OpenShortcutCheatsheet,
    SelectTrack { track_id: TrackId },
    ToggleTrackMute { track_id: TrackId },
    ToggleTrackSolo { track_id: TrackId },
    LoadPreset { preset_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionMove {
    Next,
    Prev,
    PageDown,
    PageUp,
    First,
    Last,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteAction {
    OpenPalette,
    OpenCheatsheet,
    Close,
    SetQuery(String),
    AppendQueryChar(char),
    BackspaceQuery,
    ClearQuery,
    SelectScopeFilter(CommandScopeFilter),
    MoveSelection(SelectionMove),
    SelectIndex(usize),
    ExecuteSelected,
    ExecuteById(String),
    SetCheatsheetQuery(String),
    SelectCheatsheetCategory(Option<CheatsheetCategory>),
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteKeyInput {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    Backspace,
    Tab,
    F1,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PaletteKeyModifiers {
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

impl PaletteKeyModifiers {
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: CommandCategory,
    pub keywords: Vec<String>,
    pub shortcut_hint: Option<String>,
    pub target: CommandPaletteTarget,
    pub recommended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatchResult {
    pub score: i32,
    pub matched_spans: Vec<MatchSpan>,
    pub matched_in_title: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedCommand {
    pub entry: CommandEntry,
    pub score: i32,
    pub matched_spans: Vec<MatchSpan>,
    pub is_recent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheatsheetEntry {
    pub id: String,
    pub label: String,
    pub key_hint: String,
    pub category: CheatsheetCategory,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaletteFocusEffect {
    pub should_focus_search_input: bool,
    pub should_restore_workspace_focus: bool,
    pub active_input_key: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandPaletteOutcome {
    pub changed: bool,
    pub executed: Option<CommandPaletteTarget>,
    pub focus_effect: PaletteFocusEffect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommandPaletteViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub palette_card_width: f32,
    pub palette_card_max_height: f32,
    pub palette_list_height: f32,
    pub cheatsheet_card_width: f32,
    pub cheatsheet_card_max_height: f32,
    pub cheatsheet_list_height: f32,
    pub cheatsheet_two_column: bool,
    pub compact_layout: bool,
}

impl CommandPaletteViewportMetrics {
    pub fn from_viewport(viewport_width: f32, viewport_height: f32, scale_factor: f32) -> Self {
        let safe_w = if viewport_width.is_finite() {
            viewport_width.max(320.0)
        } else {
            1024.0
        };
        let safe_h = if viewport_height.is_finite() {
            viewport_height.max(320.0)
        } else {
            720.0
        };
        let safe_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let logical_w = (safe_w / safe_scale).max(320.0);
        let logical_h = (safe_h / safe_scale).max(320.0);
        let compact_layout = logical_w < 820.0 || logical_h < 560.0;

        let palette_card_width = (safe_w - 48.0).clamp(300.0, 680.0);
        let palette_card_max_height = (safe_h - 64.0).clamp(260.0, 560.0);
        let palette_chrome_h = if compact_layout { 172.0 } else { 184.0 };
        let palette_list_height = (palette_card_max_height - palette_chrome_h).max(110.0);

        let cheatsheet_card_width = (safe_w - 48.0).clamp(300.0, 860.0);
        let cheatsheet_card_max_height = (safe_h - 64.0).clamp(260.0, 600.0);
        let cheatsheet_chrome_h = if compact_layout { 168.0 } else { 180.0 };
        let cheatsheet_list_height = (cheatsheet_card_max_height - cheatsheet_chrome_h).max(110.0);
        let cheatsheet_two_column = cheatsheet_card_width >= 680.0;

        Self {
            viewport_width: safe_w,
            viewport_height: safe_h,
            scale_factor: safe_scale,
            palette_card_width,
            palette_card_max_height,
            palette_list_height,
            cheatsheet_card_width,
            cheatsheet_card_max_height,
            cheatsheet_list_height,
            cheatsheet_two_column,
            compact_layout,
        }
    }
}
