#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FacetGroup {
    Instrument,
    Genre,
    Mood,
    BpmRange,
    Key,
    LoopKind,
    Rating,
}

impl FacetGroup {
    pub const ALL: [Self; 7] = [
        Self::Instrument,
        Self::Genre,
        Self::Mood,
        Self::BpmRange,
        Self::Key,
        Self::LoopKind,
        Self::Rating,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopKindFilter {
    #[default]
    All,
    OneShot,
    Loop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    Name,
    Bpm,
    Duration,
    Rating,
    Loudness,
}

impl SortOrder {
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::Bpm,
        Self::Duration,
        Self::Rating,
        Self::Loudness,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BpmRangeFilter {
    pub min: Option<f32>,
    pub max: Option<f32>,
}

impl BpmRangeFilter {
    pub fn is_active(&self) -> bool {
        self.min.is_some() || self.max.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartCollectionVm {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub pinned: bool,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetOptionVm {
    pub id: String,
    pub label: String,
    pub count: usize,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetTreeGroupVm {
    pub group: FacetGroup,
    pub label: String,
    pub options: Vec<FacetOptionVm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagCapsuleVm {
    pub id: String,
    pub label: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrowserRowVm {
    pub sample_id: u64,
    pub display_name: String,
    pub is_loop: bool,
    pub bpm_label: String,
    pub key_label: String,
    pub duration_label: String,
    pub lufs_label: String,
    pub rating: u8,
    pub favorite: bool,
    pub missing: bool,
    pub selected: bool,
    pub waveform_bars: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DragPreviewState {
    pub active: bool,
    pub sample_ids: Vec<u64>,
    pub label: String,
    pub pointer_x: f32,
    pub pointer_y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BrowserAction {
    SetSearchText(String),
    ToggleFacetGroup(FacetGroup),
    ToggleFacetOption {
        group: FacetGroup,
        option_id: String,
    },
    ToggleTagCapsule(String),
    SelectSmartCollection(Option<String>),
    SetLoopKindFilter(LoopKindFilter),
    SetBpmRange(BpmRangeFilter),
    SetKeyFilter(Option<String>),
    SetSortOrder(SortOrder),
    ToggleSortDirection,
    ClearAllFilters,
    MoveSelectionUp,
    MoveSelectionDown,
    SelectSample(u64),
    ToggleMultiSelect(u64),
    ToggleFavorite(u64),
    SetRating {
        sample_id: u64,
        rating: u8,
    },
    ScrollBy(isize),
    BeginDrag {
        sample_ids: Vec<u64>,
        label: String,
        pointer_x: f32,
        pointer_y: f32,
    },
    UpdateDrag {
        pointer_x: f32,
        pointer_y: f32,
    },
    EndDrag,
}
