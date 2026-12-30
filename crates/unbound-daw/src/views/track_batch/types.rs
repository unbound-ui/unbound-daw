use unbound_daw_core::folder_vca::TrackFolderId;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::track_batch::{SequenceStyle, TrackInstrumentCategory};

pub const fn track_batch_key(name: &str) -> u64 {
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

pub const fn indexed_track_batch_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_TRACK_BATCH_ROOT: u64 = track_batch_key("track_batch.root");
pub const KEY_TRACK_BATCH_HEADER: u64 = track_batch_key("track_batch.header");
pub const KEY_TRACK_BATCH_TAB_ROW: u64 = track_batch_key("track_batch.tab_row");
pub const KEY_TRACK_BATCH_TAB_RENAME: u64 = track_batch_key("track_batch.tab.rename");
pub const KEY_TRACK_BATCH_TAB_COLOR_MIX: u64 = track_batch_key("track_batch.tab.color_mix");
pub const KEY_TRACK_BATCH_TAB_VISIBILITY: u64 = track_batch_key("track_batch.tab.visibility");
pub const KEY_TRACK_BATCH_TAB_PRESETS: u64 = track_batch_key("track_batch.tab.presets");
pub const KEY_TRACK_BATCH_UNDO_BTN: u64 = track_batch_key("track_batch.undo_btn");
pub const KEY_TRACK_BATCH_REDO_BTN: u64 = track_batch_key("track_batch.redo_btn");
pub const KEY_TRACK_BATCH_SELECT_ALL_BTN: u64 = track_batch_key("track_batch.select_all_btn");
pub const KEY_TRACK_BATCH_CLEAR_SEL_BTN: u64 = track_batch_key("track_batch.clear_sel_btn");
pub const KEY_TRACK_BATCH_BODY: u64 = track_batch_key("track_batch.body");
pub const KEY_TRACK_BATCH_STATUS_BAR: u64 = track_batch_key("track_batch.status_bar");

pub const KEY_TRACK_BATCH_RENAME_APPLY_BTN: u64 = track_batch_key("track_batch.rename.apply_btn");
pub const KEY_TRACK_BATCH_RENAME_CAT_BTN: u64 =
    track_batch_key("track_batch.rename.by_category_btn");
pub const KEY_TRACK_BATCH_RENAME_SEQ_OFF_BTN: u64 = track_batch_key("track_batch.rename.seq_off");
pub const KEY_TRACK_BATCH_RENAME_SEQ_PAD_BTN: u64 = track_batch_key("track_batch.rename.seq_pad");
pub const KEY_TRACK_BATCH_RENAME_SEQ_PLAIN_BTN: u64 =
    track_batch_key("track_batch.rename.seq_plain");
pub const KEY_TRACK_BATCH_RENAME_SEQ_ALPHA_BTN: u64 =
    track_batch_key("track_batch.rename.seq_alpha");

pub const KEY_TRACK_BATCH_GRADIENT_CANVAS: u64 =
    track_batch_key("track_batch.color.gradient_canvas");
pub const KEY_TRACK_BATCH_COLOR_CAT_BTN: u64 = track_batch_key("track_batch.color.by_category_btn");
pub const KEY_TRACK_BATCH_COLOR_GRADIENT_BTN: u64 =
    track_batch_key("track_batch.color.gradient_btn");
pub const KEY_TRACK_BATCH_COLOR_START_BTN: u64 =
    track_batch_key("track_batch.color.start_next_btn");
pub const KEY_TRACK_BATCH_COLOR_END_BTN: u64 = track_batch_key("track_batch.color.end_next_btn");
pub const KEY_TRACK_BATCH_GAIN_DOWN_BTN: u64 = track_batch_key("track_batch.mix.gain_down_btn");
pub const KEY_TRACK_BATCH_GAIN_UP_BTN: u64 = track_batch_key("track_batch.mix.gain_up_btn");
pub const KEY_TRACK_BATCH_PAN_CANVAS: u64 = track_batch_key("track_batch.mix.pan_canvas");
pub const KEY_TRACK_BATCH_PAN_NARROW_BTN: u64 = track_batch_key("track_batch.mix.pan_narrow_btn");
pub const KEY_TRACK_BATCH_PAN_WIDE_BTN: u64 = track_batch_key("track_batch.mix.pan_wide_btn");
pub const KEY_TRACK_BATCH_PAN_ALT_BTN: u64 = track_batch_key("track_batch.mix.pan_alt_btn");
pub const KEY_TRACK_BATCH_PAN_APPLY_BTN: u64 = track_batch_key("track_batch.mix.pan_apply_btn");

pub const KEY_TRACK_BATCH_HIDE_EMPTY_BTN: u64 = track_batch_key("track_batch.vis.hide_empty_btn");
pub const KEY_TRACK_BATCH_HIDE_MUTED_BTN: u64 = track_batch_key("track_batch.vis.hide_muted_btn");
pub const KEY_TRACK_BATCH_HIDE_FROZEN_BTN: u64 = track_batch_key("track_batch.vis.hide_frozen_btn");
pub const KEY_TRACK_BATCH_RESET_FILTER_BTN: u64 = track_batch_key("track_batch.vis.reset_btn");
pub const KEY_TRACK_BATCH_APPLY_VIS_BTN: u64 = track_batch_key("track_batch.vis.apply_btn");

pub const KEY_TRACK_BATCH_PRESET_SAVE_BTN: u64 = track_batch_key("track_batch.preset.save_btn");

pub const KEY_TRACK_BATCH_RENAME_ROW_BASE: u64 = track_batch_key("track_batch.rename.row");
pub const KEY_TRACK_BATCH_RENAME_ROW_TEXT_BASE: u64 =
    track_batch_key("track_batch.rename.row_text");
pub const KEY_TRACK_BATCH_RENAME_ROW_ISSUE_BASE: u64 =
    track_batch_key("track_batch.rename.row_issue");
pub const KEY_TRACK_BATCH_VIS_CAT_BTN_BASE: u64 = track_batch_key("track_batch.vis.cat_btn");
pub const KEY_TRACK_BATCH_PRESET_ROW_BASE: u64 = track_batch_key("track_batch.preset.row");
pub const KEY_TRACK_BATCH_PRESET_NAME_BASE: u64 = track_batch_key("track_batch.preset.name");
pub const KEY_TRACK_BATCH_PRESET_META_BASE: u64 = track_batch_key("track_batch.preset.meta");
pub const KEY_TRACK_BATCH_PRESET_LOAD_BASE: u64 = track_batch_key("track_batch.preset.load");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TrackBatchTab {
    #[default]
    BatchRename,
    ColorAndMix,
    VisibilityFilter,
    TrackPresets,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackBatchViewportMetrics {
    pub width: f32,
    pub height: f32,
    pub scale_factor: f32,
}

impl TrackBatchViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            width: width.max(640.0),
            height: height.max(420.0),
            scale_factor: scale_factor.clamp(1.0, 3.0),
        }
    }

    pub fn is_compact(self) -> bool {
        self.width < 920.0
    }
}

impl Default for TrackBatchViewportMetrics {
    fn default() -> Self {
        Self::from_viewport(1160.0, 680.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrackBatchAction {
    SelectTab(TrackBatchTab),
    ToggleTrackSelection(TrackId),
    SelectAllTracks,
    ClearSelection,
    SetRenamePrefix(String),
    SetRenameSuffix(String),
    SetRenameFindReplace {
        find: String,
        replace: String,
    },
    SetRenameSequenceStyle(Option<SequenceStyle>),
    ToggleRenameByCategory,
    ApplyBatchRename,
    CycleGradientStartColor,
    CycleGradientEndColor,
    SetGradientRange {
        start: u8,
        end: u8,
    },
    ApplyColorByCategory,
    ApplyColorGradient,
    ApplyFolderInheritColor {
        folder_id: TrackFolderId,
        step_stride: u8,
    },
    AdjustSelectedGainDb(f64),
    AdjustPanSpreadWidth(f64),
    TogglePanAlternateSides,
    ApplyPanSpread,
    ToggleHideEmpty,
    ToggleHideMuted,
    ToggleHideFrozen,
    ToggleVisibilityCategory(TrackInstrumentCategory),
    SetVisibilitySearch(String),
    ResetVisibilityFilter,
    ApplyVisibilityFilter,
    SetPresetSearch(String),
    SetPresetCategoryFilter(Option<TrackInstrumentCategory>),
    SavePrimaryTrackAsPreset {
        preset_id: String,
        preset_name: String,
        tags: Vec<String>,
    },
    LoadPresetToSelectedTracks {
        preset_id: String,
    },
    Undo,
    Redo,
}
