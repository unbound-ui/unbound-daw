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

pub const fn indexed_palette_key(base: u64, idx: usize) -> u64 {
    base ^ ((idx as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_PALETTE_OVERLAY: u64 = palette_key("daw_cmd_palette_overlay");
pub const KEY_PALETTE_DIALOG: u64 = palette_key("daw_cmd_palette_dialog");
pub const KEY_PALETTE_SEARCH_BAR: u64 = palette_key("daw_cmd_palette_search_bar");
pub const KEY_PALETTE_SEARCH_INPUT: u64 = palette_key("daw_cmd_palette_search_input");
pub const KEY_PALETTE_PREFIX_BADGE: u64 = palette_key("daw_cmd_palette_prefix_badge");
pub const KEY_PALETTE_COUNT_BADGE: u64 = palette_key("daw_cmd_palette_count_badge");
pub const KEY_PALETTE_CLOSE_BTN: u64 = palette_key("daw_cmd_palette_close_btn");
pub const KEY_PALETTE_RESULTS_SCROLL: u64 = palette_key("daw_cmd_palette_results_scroll");
pub const KEY_PALETTE_RESULTS_LIST: u64 = palette_key("daw_cmd_palette_results_list");
pub const KEY_PALETTE_ROW_BASE: u64 = palette_key("daw_cmd_palette_row");
pub const KEY_PALETTE_ROW_SPAN_BASE: u64 = palette_key("daw_cmd_palette_row_span");
pub const KEY_PALETTE_EMPTY_STATE: u64 = palette_key("daw_cmd_palette_empty_state");
pub const KEY_PALETTE_FOOTER: u64 = palette_key("daw_cmd_palette_footer");
pub const KEY_PALETTE_FILTER_BAR: u64 = palette_key("daw_cmd_palette_filter_bar");

pub const KEY_CHEATSHEET_OVERLAY: u64 = palette_key("daw_cheatsheet_overlay");
pub const KEY_CHEATSHEET_DIALOG: u64 = palette_key("daw_cheatsheet_dialog");
pub const KEY_CHEATSHEET_HEADER: u64 = palette_key("daw_cheatsheet_header");
pub const KEY_CHEATSHEET_FILTER_BAR: u64 = palette_key("daw_cheatsheet_filter_bar");
pub const KEY_CHEATSHEET_FILTER_INPUT: u64 = palette_key("daw_cheatsheet_filter_input");
pub const KEY_CHEATSHEET_CLOSE_BTN: u64 = palette_key("daw_cheatsheet_close_btn");
pub const KEY_CHEATSHEET_SCROLL: u64 = palette_key("daw_cheatsheet_scroll");
pub const KEY_CHEATSHEET_GRID: u64 = palette_key("daw_cheatsheet_grid");
pub const KEY_CHEATSHEET_GROUP_BASE: u64 = palette_key("daw_cheatsheet_group");
pub const KEY_CHEATSHEET_ROW_BASE: u64 = palette_key("daw_cheatsheet_row");
pub const KEY_CHEATSHEET_KEYCAP_BASE: u64 = palette_key("daw_cheatsheet_keycap");
pub const KEY_CHEATSHEET_EMPTY: u64 = palette_key("daw_cheatsheet_empty");
pub const KEY_CHEATSHEET_CAT_BTN_BASE: u64 = palette_key("daw_cheatsheet_cat_btn");

pub const MAX_MRU_ENTRIES: usize = 16;
pub const DEFAULT_PAGE_SIZE: usize = 6;
pub const DEFAULT_MAX_RESULTS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CommandCategory {
    Command,
    Track,
    Preset,
    Shortcut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SearchPrefix {
    #[default]
    All,
    CommandOnly,
    TrackOnly,
    PresetOnly,
}

impl SearchPrefix {
    pub const fn matches_category(self, category: CommandCategory) -> bool {
        match self {
            Self::All => true,
            Self::CommandOnly => {
                matches!(
                    category,
                    CommandCategory::Command | CommandCategory::Shortcut
                )
            }
            Self::TrackOnly => matches!(category, CommandCategory::Track),
            Self::PresetOnly => matches!(category, CommandCategory::Preset),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShortcutCategory {
    TransportAndRecord,
    ArrangementAndEdit,
    ViewAndWorkspace,
    ProjectAndExport,
}

impl ShortcutCategory {
    pub const ALL: [Self; 4] = [
        Self::TransportAndRecord,
        Self::ArrangementAndEdit,
        Self::ViewAndWorkspace,
        Self::ProjectAndExport,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HighlightSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteTarget {
    TogglePlay,
    Stop,
    ToggleLoop,
    ToggleRecord,
    Undo,
    Redo,
    ZoomInTimeline,
    ZoomOutTimeline,
    ToggleAutomationOverlay,
    ToggleSnapToGrid,
    OpenProject,
    SaveProject,
    ImportMidi,
    ImportAudio,
    ExportWav,
    SelectDrawerTab(usize),
    ToggleTheme(ThemeKind),
    OpenShortcutsCheatsheet,
    ShowShortcutsCategory(ShortcutCategory),
    JumpToTrack(TrackId),
    ToggleTrackMute(TrackId),
    ToggleTrackSolo(TrackId),
    LoadPreset(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: CommandCategory,
    pub shortcut_hint: Option<String>,
    pub keywords: String,
    pub target: CommandPaletteTarget,
    pub recommended: bool,
    pub title_lower: String,
    pub subtitle_lower: String,
    pub keywords_lower: String,
}

impl CommandEntry {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        category: CommandCategory,
        shortcut_hint: Option<String>,
        keywords: impl Into<String>,
        target: CommandPaletteTarget,
    ) -> Self {
        let id = id.into();
        let title = title.into();
        let subtitle = subtitle.into();
        let keywords = keywords.into();
        let title_lower = title.to_lowercase();
        let subtitle_lower = subtitle.to_lowercase();
        let keywords_lower = keywords.to_lowercase();
        Self {
            id,
            title,
            subtitle,
            category,
            shortcut_hint,
            keywords,
            target,
            recommended: false,
            title_lower,
            subtitle_lower,
            keywords_lower,
        }
    }

    pub const fn with_recommended(mut self, recommended: bool) -> Self {
        self.recommended = recommended;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandMatch {
    pub entry_index: usize,
    pub score: i64,
    pub title_highlights: Vec<HighlightSpan>,
    pub matched_via_mru: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutCheatsheetItem {
    pub label: String,
    pub key_hint: String,
    pub key_caps: Vec<String>,
    pub category: ShortcutCategory,
    pub label_lower: String,
    pub key_hint_lower: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteAction {
    Open,
    Close,
    UpdateQuery(String),
    ApplyPrefix(SearchPrefix),
    MoveSelection(i32),
    PageMove(i32),
    SelectIndex(usize),
    ConfirmSelection,
    ExecuteTarget(CommandPaletteTarget),
    OpenCheatsheet,
    CloseCheatsheet,
    UpdateCheatsheetFilter(String),
    SelectCheatsheetCategory(Option<ShortcutCategory>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteOutcome {
    None,
    Changed,
    Executed {
        entry_id: String,
        target: CommandPaletteTarget,
    },
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKeyInput {
    ArrowUp,
    ArrowDown,
    PageUp,
    PageDown,
    Enter,
    Escape,
    Tab,
    ShiftTab,
    OpenPalette,
    OpenCheatsheet,
    Backspace,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommandPaletteViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub dialog_width: f32,
    pub dialog_max_height: f32,
    pub list_height: f32,
    pub cheatsheet_width: f32,
    pub cheatsheet_height: f32,
    pub cheatsheet_cols: usize,
}

impl CommandPaletteViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(640.0);
        let h = height_logical.max(480.0);
        let compact = w < 1120.0 || h < 760.0;
        let dialog_width = (w - if compact { 64.0 } else { 140.0 }).clamp(560.0, 720.0);
        let dialog_max_height = (h - if compact { 72.0 } else { 120.0 }).clamp(380.0, 560.0);
        let list_height = (dialog_max_height - if compact { 164.0 } else { 176.0 }).max(180.0);
        let cheatsheet_width = (w - if compact { 48.0 } else { 120.0 }).clamp(620.0, 920.0);
        let cheatsheet_height = (h - if compact { 64.0 } else { 104.0 }).clamp(400.0, 620.0);
        let cheatsheet_cols = if w < 780.0 { 1 } else { 2 };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            dialog_width,
            dialog_max_height,
            list_height,
            cheatsheet_width,
            cheatsheet_height,
            cheatsheet_cols,
        }
    }
}
