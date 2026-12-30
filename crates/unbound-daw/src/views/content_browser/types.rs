use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::preset_library::{PresetKind, PresetSummary, TagMatchMode};
use unbound_ui::theme::ThemeKind;

use crate::views::content_browser::copy::{
    COPY_KIND_DEMO_SONG, COPY_KIND_DRUM_KIT, COPY_KIND_FX_CHAIN, COPY_KIND_INSTRUMENT,
    COPY_KIND_MASTERING, COPY_ROOT_ALL, COPY_ROOT_DEMO_SONGS, COPY_ROOT_DRUMS, COPY_ROOT_FAVORITES,
    COPY_ROOT_FX_CHAINS, COPY_ROOT_INSTRUMENTS, COPY_ROOT_MASTERING, COPY_SORT_CATEGORY,
    COPY_SORT_KIND, COPY_SORT_NAME, COPY_SOURCE_FACTORY, COPY_SOURCE_USER,
};

pub const fn browser_key(name: &str) -> u64 {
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

pub const fn indexed_key(prefix: &str, index: u64) -> u64 {
    browser_key(prefix) ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

pub const KEY_BROWSER_ROOT: u64 = browser_key("daw_content_browser_root");
pub const KEY_BROWSER_HEADER: u64 = browser_key("daw_content_browser_header");
pub const KEY_BROWSER_STATUS: u64 = browser_key("daw_content_browser_status");
pub const KEY_BROWSER_TOOLBAR: u64 = browser_key("daw_content_browser_toolbar");
pub const KEY_BROWSER_TAGS_ROW: u64 = browser_key("daw_content_browser_tags_row");
pub const KEY_BROWSER_MAIN_ROW: u64 = browser_key("daw_content_browser_main_row");
pub const KEY_BROWSER_TREE_PANEL: u64 = browser_key("daw_content_browser_tree_panel");
pub const KEY_BROWSER_LIST_PANEL: u64 = browser_key("daw_content_browser_list_panel");
pub const KEY_BROWSER_LIST_SCROLL: u64 = browser_key("daw_content_browser_list_scroll");
pub const KEY_BROWSER_DRAG_BANNER: u64 = browser_key("daw_content_browser_drag_banner");
pub const KEY_BROWSER_AUDITION_DOCK: u64 = browser_key("daw_content_browser_audition_dock");
pub const KEY_BROWSER_AUDITION_CANVAS: u64 = browser_key("daw_content_browser_audition_canvas");
pub const KEY_BROWSER_AUDITION_STOP_BTN: u64 = browser_key("daw_content_browser_audition_stop_btn");
pub const KEY_BROWSER_AUDITION_AUTO_BTN: u64 = browser_key("daw_content_browser_audition_auto_btn");
pub const KEY_BROWSER_FAVORITES_TOGGLE: u64 = browser_key("daw_content_browser_favorites_toggle");
pub const KEY_BROWSER_TAG_MODE_TOGGLE: u64 = browser_key("daw_content_browser_tag_mode_toggle");
pub const KEY_BROWSER_CLEAR_FILTERS_BTN: u64 = browser_key("daw_content_browser_clear_filters_btn");

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ContentBrowserError {
    #[error("item '{0}' was not found in content browser")]
    ItemNotFound(String),
    #[error("non-finite numeric value is not allowed")]
    NonFiniteValue,
    #[error("item '{item_id}' cannot be dropped onto target {target:?}")]
    IncompatibleDropTarget {
        item_id: String,
        target: BrowserDropTarget,
    },
    #[error("no active drag session")]
    NoActiveDrag,
    #[error("favorites serialization failed: {0}")]
    SerializationFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserItemKind {
    InstrumentPreset,
    DrumKitPreset,
    FxChainPreset,
    MasteringStripPreset,
    DemoSong,
}

impl BrowserItemKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::InstrumentPreset => COPY_KIND_INSTRUMENT,
            Self::DrumKitPreset => COPY_KIND_DRUM_KIT,
            Self::FxChainPreset => COPY_KIND_FX_CHAIN,
            Self::MasteringStripPreset => COPY_KIND_MASTERING,
            Self::DemoSong => COPY_KIND_DEMO_SONG,
        }
    }

    pub const fn root_kind(self) -> BrowserRootKind {
        match self {
            Self::InstrumentPreset => BrowserRootKind::Instruments,
            Self::DrumKitPreset => BrowserRootKind::Drums,
            Self::FxChainPreset => BrowserRootKind::FxChains,
            Self::MasteringStripPreset => BrowserRootKind::Mastering,
            Self::DemoSong => BrowserRootKind::DemoSongs,
        }
    }

    pub const fn sort_rank(self) -> u8 {
        match self {
            Self::InstrumentPreset => 0,
            Self::DrumKitPreset => 1,
            Self::FxChainPreset => 2,
            Self::MasteringStripPreset => 3,
            Self::DemoSong => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserItemSource {
    Factory,
    User,
}

impl BrowserItemSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Factory => COPY_SOURCE_FACTORY,
            Self::User => COPY_SOURCE_USER,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DemoSongMetadata {
    pub id: String,
    pub title: String,
    pub genre: String,
    pub bpm: u16,
    pub duration_sec: f32,
    pub track_count: usize,
    pub tags: BTreeSet<String>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowserItem {
    pub id: String,
    pub name: String,
    pub kind: BrowserItemKind,
    pub source: BrowserItemSource,
    pub category_path: String,
    pub tags: BTreeSet<String>,
    pub author: String,
    pub description: String,
    pub bpm: Option<u16>,
    pub duration_sec: Option<f32>,
    pub builtin_readonly: bool,
}

impl BrowserItem {
    pub fn from_preset_summary(summary: &PresetSummary) -> Self {
        let category_path = summary.category.as_str().to_string();
        let kind = match summary.kind {
            PresetKind::SynthPatch => {
                if category_path.starts_with("fx") || category_path.starts_with("effects") {
                    BrowserItemKind::FxChainPreset
                } else if category_path.starts_with("drums") {
                    BrowserItemKind::DrumKitPreset
                } else {
                    BrowserItemKind::InstrumentPreset
                }
            }
            PresetKind::DrumSamplerKit => BrowserItemKind::DrumKitPreset,
            PresetKind::MasteringChain => {
                if category_path.starts_with("fx") || category_path.starts_with("effects") {
                    BrowserItemKind::FxChainPreset
                } else {
                    BrowserItemKind::MasteringStripPreset
                }
            }
        };
        let source = if summary.builtin_readonly {
            BrowserItemSource::Factory
        } else {
            BrowserItemSource::User
        };
        let tags = summary
            .tags
            .iter()
            .map(|t| t.as_str().to_string())
            .collect::<BTreeSet<_>>();
        Self {
            id: summary.id.as_str().to_string(),
            name: summary.name.as_str().to_string(),
            kind,
            source,
            category_path,
            tags,
            author: summary.author.as_str().to_string(),
            description: format!("{} · {}", summary.source.as_str(), kind.label()),
            bpm: None,
            duration_sec: Some(4.0),
            builtin_readonly: summary.builtin_readonly,
        }
    }

    pub fn from_demo_song(meta: &DemoSongMetadata) -> Self {
        let genre_norm = meta.genre.trim().to_ascii_lowercase();
        let category_path = if genre_norm.is_empty() {
            "demo".to_string()
        } else {
            format!("demo/{genre_norm}")
        };
        let mut tags = meta
            .tags
            .iter()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect::<BTreeSet<_>>();
        if !genre_norm.is_empty() {
            tags.insert(genre_norm);
        }
        Self {
            id: meta.id.clone(),
            name: meta.title.clone(),
            kind: BrowserItemKind::DemoSong,
            source: BrowserItemSource::Factory,
            category_path,
            tags,
            author: "原厂示范曲".to_string(),
            description: meta.description.clone(),
            bpm: Some(meta.bpm),
            duration_sec: Some(meta.duration_sec.max(1.0)),
            builtin_readonly: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserRootKind {
    All,
    Instruments,
    Drums,
    FxChains,
    Mastering,
    DemoSongs,
    Favorites,
}

impl BrowserRootKind {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Instruments,
        Self::Drums,
        Self::FxChains,
        Self::Mastering,
        Self::DemoSongs,
        Self::Favorites,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => COPY_ROOT_ALL,
            Self::Instruments => COPY_ROOT_INSTRUMENTS,
            Self::Drums => COPY_ROOT_DRUMS,
            Self::FxChains => COPY_ROOT_FX_CHAINS,
            Self::Mastering => COPY_ROOT_MASTERING,
            Self::DemoSongs => COPY_ROOT_DEMO_SONGS,
            Self::Favorites => COPY_ROOT_FAVORITES,
        }
    }

    pub const fn index(self) -> u64 {
        match self {
            Self::All => 0,
            Self::Instruments => 1,
            Self::Drums => 2,
            Self::FxChains => 3,
            Self::Mastering => 4,
            Self::DemoSongs => 5,
            Self::Favorites => 6,
        }
    }

    pub const fn matches_kind(self, kind: BrowserItemKind) -> bool {
        match self {
            Self::All | Self::Favorites => true,
            Self::Instruments => matches!(kind, BrowserItemKind::InstrumentPreset),
            Self::Drums => matches!(kind, BrowserItemKind::DrumKitPreset),
            Self::FxChains => matches!(kind, BrowserItemKind::FxChainPreset),
            Self::Mastering => matches!(kind, BrowserItemKind::MasteringStripPreset),
            Self::DemoSongs => matches!(kind, BrowserItemKind::DemoSong),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TreeNodeKey {
    Root(BrowserRootKind),
    Category { root: BrowserRootKind, path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeNavDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserSortOrder {
    #[default]
    NameAsc,
    CategoryAsc,
    KindAsc,
}

impl BrowserSortOrder {
    pub const ALL: [Self; 3] = [Self::NameAsc, Self::CategoryAsc, Self::KindAsc];

    pub const fn label(self) -> &'static str {
        match self {
            Self::NameAsc => COPY_SORT_NAME,
            Self::CategoryAsc => COPY_SORT_CATEGORY,
            Self::KindAsc => COPY_SORT_KIND,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::NameAsc => Self::CategoryAsc,
            Self::CategoryAsc => Self::KindAsc,
            Self::KindAsc => Self::NameAsc,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserDragPayload {
    pub item_id: String,
    pub item_name: String,
    pub kind: BrowserItemKind,
    pub category_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BrowserDropTarget {
    TrackInstrument(TrackId),
    NewInstrumentTrack,
    TrackInsertSlot {
        track_id: TrackId,
        slot_index: usize,
    },
    MasterInsertSlot {
        slot_index: usize,
    },
    ProjectWorkspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickLoadContext {
    pub selected_track_id: Option<TrackId>,
    pub selected_insert_slot: usize,
    pub master_insert_slot: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EmittedBrowserEvent {
    StartAudition {
        item_id: String,
        audition_volume_db: f32,
    },
    StopAudition {
        item_id: String,
    },
    LoadInstrumentToTrack {
        item_id: String,
        track_id: TrackId,
    },
    LoadInstrumentToNewTrack {
        item_id: String,
    },
    LoadFxToTrackInsert {
        item_id: String,
        track_id: TrackId,
        slot_index: usize,
    },
    LoadFxToMasterInsert {
        item_id: String,
        slot_index: usize,
    },
    LoadMasteringToMasterInsert {
        item_id: String,
        slot_index: usize,
    },
    OpenDemoSong {
        item_id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContentBrowserAction {
    ToggleOpen(bool),
    SelectTreeNode(TreeNodeKey),
    ToggleTreeNodeExpand(TreeNodeKey),
    NavigateTree(TreeNavDirection),
    SelectItem(String),
    SetSearchQuery(String),
    ToggleTag(String),
    SetTagMatchMode(TagMatchMode),
    ToggleFavoritesOnly,
    ClearFilters,
    SetSortOrder(BrowserSortOrder),
    ToggleFavorite(String),
    StartAudition {
        item_id: String,
        audition_volume_db: f32,
    },
    StopAudition,
    SetAutoAudition(bool),
    SetAuditionVolumeDb(f32),
    TickAudition {
        delta_ms: u32,
        peak_level: f32,
    },
    BeginDrag(String),
    HoverDropTarget(Option<BrowserDropTarget>),
    CommitDrop(BrowserDropTarget),
    CancelDrag,
    QuickLoadSelected,
    QuickLoadItem(String),
    SetQuickLoadContext(QuickLoadContext),
    SetTheme(ThemeKind),
}
