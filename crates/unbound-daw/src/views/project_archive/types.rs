use std::path::PathBuf;

use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::project_archive::{
    ArchiveSourceFormat, MissingAssetReason, RelocationMatchKind,
};
use unbound_ui::math::Vec2;

pub const fn archive_view_key(name: &str) -> u64 {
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

pub const fn indexed_archive_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_ARCHIVE_ROOT: u64 = archive_view_key("daw_m8_archive_root");
pub const KEY_ARCHIVE_SCROLL: u64 = archive_view_key("daw_m8_archive_scroll");
pub const KEY_ARCHIVE_HEADER: u64 = archive_view_key("daw_m8_archive_header");
pub const KEY_ARCHIVE_TAB_ROW: u64 = archive_view_key("daw_m8_archive_tab_row");
pub const KEY_TAB_CONFIRM_BTN: u64 = archive_view_key("daw_m8_tab_confirm_btn");
pub const KEY_TAB_METADATA_BTN: u64 = archive_view_key("daw_m8_tab_metadata_btn");
pub const KEY_TAB_RELOCATOR_BTN: u64 = archive_view_key("daw_m8_tab_relocator_btn");
pub const KEY_ARCHIVE_STATUS_TEXT: u64 = archive_view_key("daw_m8_archive_status_text");

pub const KEY_CONFIRM_PANEL: u64 = archive_view_key("daw_m8_confirm_panel");
pub const KEY_CONFIRM_COMPAT_BTN: u64 = archive_view_key("daw_m8_confirm_compat_btn");
pub const KEY_CONFIRM_SAVE_BTN: u64 = archive_view_key("daw_m8_confirm_save_btn");
pub const KEY_ARCHIVE_DEDUP_CANVAS: u64 = archive_view_key("daw_m8_dedup_canvas");

pub const KEY_METADATA_PANEL: u64 = archive_view_key("daw_m8_metadata_panel");
pub const KEY_METADATA_SAVE_BTN: u64 = archive_view_key("daw_m8_metadata_save_btn");

pub const KEY_RELOCATOR_DIALOG: u64 = archive_view_key("daw_m8_relocator_dialog");
pub const KEY_RELOC_SCAN_BTN: u64 = archive_view_key("daw_m8_reloc_scan_btn");
pub const KEY_RELOC_BATCH_APPLY_BTN: u64 = archive_view_key("daw_m8_reloc_batch_apply_btn");
pub const KEY_RELOC_PLACEHOLDER_ALL_BTN: u64 = archive_view_key("daw_m8_reloc_placeholder_all_btn");
pub const KEY_RELOC_ROW_BASE: u64 = archive_view_key("daw_m8_reloc_row_base");
pub const KEY_RELOC_USE_CAND_BTN_BASE: u64 = archive_view_key("daw_m8_reloc_use_cand_btn");
pub const KEY_RELOC_MANUAL_BTN_BASE: u64 = archive_view_key("daw_m8_reloc_manual_btn");
pub const KEY_RELOC_SILENT_BTN_BASE: u64 = archive_view_key("daw_m8_reloc_silent_btn");

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ArchiveDialogTab {
    #[default]
    ArchiveConfirm,
    MetadataEditor,
    MissingAssetRelocator,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectArchiveViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub dedup_bar_size: Vec2,
}

impl ProjectArchiveViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(360.0);
        let h = height_logical.max(240.0);
        let narrow = w < 1_080.0;
        let bar_w = (w - if narrow { 40.0 } else { 64.0 }).clamp(220.0, 960.0);
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            narrow,
            dedup_bar_size: Vec2::new(bar_w, if narrow { 16.0 } else { 20.0 }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveConfirmModel {
    pub source_format: ArchiveSourceFormat,
    pub total_asset_refs: usize,
    pub unique_content_blocks: usize,
    pub deduplicated_refs: usize,
    pub total_logical_bytes: u64,
    pub total_stored_bytes: u64,
    pub saved_bytes: u64,
    pub write_legacy_compat: bool,
    pub is_saving: bool,
}

impl Default for ArchiveConfirmModel {
    fn default() -> Self {
        Self {
            source_format: ArchiveSourceFormat::ArchiveV2,
            total_asset_refs: 0,
            unique_content_blocks: 0,
            deduplicated_refs: 0,
            total_logical_bytes: 0,
            total_stored_bytes: 0,
            saved_bytes: 0,
            write_legacy_compat: true,
            is_saving: false,
        }
    }
}

impl ArchiveConfirmModel {
    pub fn saved_ratio(&self) -> f32 {
        if self.total_logical_bytes == 0 {
            return 0.0;
        }
        (self.saved_bytes as f64 / self.total_logical_bytes as f64).clamp(0.0, 1.0) as f32
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetadataEditorModel {
    pub title: String,
    pub author: String,
    pub producer: String,
    pub key_signature: String,
    pub bpm_summary: String,
    pub copyright: String,
    pub isrc: String,
    pub custom_tags: Vec<String>,
    pub production_notes: String,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelocationCandidateUi {
    pub candidate_index: usize,
    pub file_name: String,
    pub display_path: String,
    pub match_kind: RelocationMatchKind,
    pub score: u16,
    pub byte_len: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RelocationRowDecision {
    #[default]
    AutoBest,
    SelectedCandidate(usize),
    ManualReplace(PathBuf),
    SilentPlaceholder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAssetRowUi {
    pub asset_id: AudioAssetId,
    pub original_name: String,
    pub expected_path: String,
    pub expected_duration_ms: u64,
    pub expected_sample_rate_hz: u32,
    pub referencing_track_names: Vec<String>,
    pub reason: MissingAssetReason,
    pub candidates: Vec<RelocationCandidateUi>,
    pub has_conflict: bool,
    pub decision: RelocationRowDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectArchiveAction {
    SelectTab(ArchiveDialogTab),
    ToggleLegacyCompat,
    ConfirmArchiveSave,
    SetMetadataField {
        field: String,
        value: String,
    },
    SaveMetadata,
    TriggerScanSearchDirs,
    SelectCandidate {
        asset_id: AudioAssetId,
        candidate_index: usize,
    },
    RequestManualReplace {
        asset_id: AudioAssetId,
        replacement_path: Option<PathBuf>,
    },
    MarkSilentPlaceholder {
        asset_id: AudioAssetId,
    },
    ApplyBatchRelocation,
    OpenAllWithSilentPlaceholders,
}
