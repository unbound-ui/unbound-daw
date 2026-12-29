use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::automation::AutomationLane;
use crate::id::{AutomationLaneId, IdAllocator, TrackId};
use crate::model::Track;
use crate::patch::NonEmptyString;
use crate::timebase::{Tick, TickDuration, TickRange};

pub const ARRANGER_TRACK_EXTENSION_KEY: &str = "arranger_track_v1";
pub const ARRANGER_TRACK_SCHEMA_VERSION_V1: u32 = 1;
pub const MAX_ARRANGER_COLOR_INDEX: u8 = 11;
pub const DEFAULT_ARRANGER_HISTORY_DEPTH: usize = 128;

fn default_schema_version() -> u32 {
    ARRANGER_TRACK_SCHEMA_VERSION_V1
}

fn default_next_section_id() -> u64 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ArrangerSectionId(u64);

impl ArrangerSectionId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangerSectionKind {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Outro,
    Custom,
}

impl ArrangerSectionKind {
    pub const ALL: [Self; 7] = [
        Self::Intro,
        Self::Verse,
        Self::PreChorus,
        Self::Chorus,
        Self::Bridge,
        Self::Outro,
        Self::Custom,
    ];

    pub const fn default_color_index(self) -> u8 {
        match self {
            Self::Intro => 0,
            Self::Verse => 1,
            Self::PreChorus => 2,
            Self::Chorus => 3,
            Self::Bridge => 4,
            Self::Outro => 5,
            Self::Custom => 6,
        }
    }

    pub const fn next_kind(self) -> Self {
        match self {
            Self::Intro => Self::Verse,
            Self::Verse => Self::PreChorus,
            Self::PreChorus => Self::Chorus,
            Self::Chorus => Self::Bridge,
            Self::Bridge => Self::Outro,
            Self::Outro => Self::Custom,
            Self::Custom => Self::Intro,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangerSection {
    pub id: ArrangerSectionId,
    pub name: NonEmptyString,
    pub kind: ArrangerSectionKind,
    pub start_tick: Tick,
    pub duration_ticks: TickDuration,
    pub color_index: u8,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl ArrangerSection {
    pub fn end_tick(&self) -> Result<Tick, ArrangerTrackError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(ArrangerTrackError::TickOverflow)
    }

    pub fn tick_range(&self) -> Result<TickRange, ArrangerTrackError> {
        TickRange::from_start_and_duration(self.start_tick, self.duration_ticks)
            .map_err(|_| ArrangerTrackError::TickOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangerTrackDocument {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_next_section_id")]
    pub next_section_id: u64,
    #[serde(default)]
    pub sections: Vec<ArrangerSection>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for ArrangerTrackDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl ArrangerTrackDocument {
    pub fn new() -> Self {
        Self {
            schema_version: ARRANGER_TRACK_SCHEMA_VERSION_V1,
            next_section_id: 1,
            sections: Vec::new(),
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn len(&self) -> usize {
        self.sections.len()
    }

    pub fn section(&self, id: ArrangerSectionId) -> Option<&ArrangerSection> {
        self.sections.iter().find(|sec| sec.id == id)
    }

    pub fn section_index(&self, id: ArrangerSectionId) -> Option<usize> {
        self.sections.iter().position(|sec| sec.id == id)
    }

    pub fn section_at_tick(&self, tick: Tick) -> Option<&ArrangerSection> {
        self.sections.iter().find(|sec| {
            let end = sec
                .start_tick
                .get()
                .saturating_add(sec.duration_ticks.get());
            tick.get() >= sec.start_tick.get() && tick.get() < end
        })
    }

    pub fn allocate_section_id(&mut self) -> Result<ArrangerSectionId, ArrangerTrackError> {
        let max_existing = self
            .sections
            .iter()
            .map(|sec| sec.id.get())
            .max()
            .unwrap_or(0);
        let floor = max_existing
            .checked_add(1)
            .ok_or(ArrangerTrackError::IdOverflow)?;
        if self.next_section_id < floor {
            self.next_section_id = floor;
        }
        let allocated = self.next_section_id;
        self.next_section_id = allocated
            .checked_add(1)
            .ok_or(ArrangerTrackError::IdOverflow)?;
        Ok(ArrangerSectionId::new(allocated))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArrangerTrackError {
    #[error("arranger section {0:?} not found")]
    SectionNotFound(ArrangerSectionId),
    #[error("duplicate arranger section id {0:?}")]
    DuplicateSectionId(ArrangerSectionId),
    #[error("arranger sections {first:?} and {second:?} overlap")]
    OverlappingSections {
        first: ArrangerSectionId,
        second: ArrangerSectionId,
    },
    #[error("arranger sections {previous:?} and {next:?} are out of chronological order")]
    SectionsOutOfOrder {
        previous: ArrangerSectionId,
        next: ArrangerSectionId,
    },
    #[error("arranger color index {0} exceeds maximum {MAX_ARRANGER_COLOR_INDEX}")]
    InvalidColorIndex(u8),
    #[error("invalid target index {target_index} for section count {section_count}")]
    InvalidTargetIndex {
        target_index: usize,
        section_count: usize,
    },
    #[error("arranger section name cannot be empty")]
    InvalidSectionName,
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error("identifier allocator overflow")]
    IdOverflow,
    #[error("unsupported arranger track schema version {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid arranger track extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ArrangerCommand {
    AddSection {
        name: NonEmptyString,
        kind: ArrangerSectionKind,
        start_tick: Tick,
        duration_ticks: TickDuration,
        color_index: Option<u8>,
    },
    RemoveSection {
        section_id: ArrangerSectionId,
    },
    RenameSection {
        section_id: ArrangerSectionId,
        name: NonEmptyString,
    },
    SetSectionKind {
        section_id: ArrangerSectionId,
        kind: ArrangerSectionKind,
        sync_color: bool,
    },
    SetSectionColor {
        section_id: ArrangerSectionId,
        color_index: u8,
    },
    ResizeSection {
        section_id: ArrangerSectionId,
        start_tick: Tick,
        duration_ticks: TickDuration,
    },
    ReorderSection {
        section_id: ArrangerSectionId,
        target_index: usize,
    },
    DuplicateSection {
        section_id: ArrangerSectionId,
        target_index: Option<usize>,
    },
    LoopSection {
        section_id: ArrangerSectionId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerProjectSnapshot {
    pub document: ArrangerTrackDocument,
    pub tracks: BTreeMap<TrackId, Track>,
    pub automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>,
    pub loop_enabled: bool,
    pub loop_region: Option<TickRange>,
    pub id_allocator: IdAllocator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerUndoRecord {
    pub command: ArrangerCommand,
    pub before: ArrangerProjectSnapshot,
    pub after: ArrangerProjectSnapshot,
    pub affected_section_id: Option<ArrangerSectionId>,
}

#[derive(Debug, Clone)]
pub struct ArrangerHistory {
    undo_stack: Vec<ArrangerUndoRecord>,
    redo_stack: Vec<ArrangerUndoRecord>,
    max_depth: usize,
}

impl Default for ArrangerHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl ArrangerHistory {
    pub fn new() -> Self {
        Self::with_max_depth(DEFAULT_ARRANGER_HISTORY_DEPTH)
    }

    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub(crate) fn push_record(&mut self, record: ArrangerUndoRecord) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record);
    }

    pub(crate) fn pop_undo(&mut self) -> Option<ArrangerUndoRecord> {
        self.undo_stack.pop()
    }

    pub(crate) fn push_redo(&mut self, record: ArrangerUndoRecord) {
        self.redo_stack.push(record);
    }

    pub(crate) fn pop_redo(&mut self) -> Option<ArrangerUndoRecord> {
        self.redo_stack.pop()
    }

    pub(crate) fn push_undo_without_clearing_redo(&mut self, record: ArrangerUndoRecord) {
        self.undo_stack.push(record);
    }
}
