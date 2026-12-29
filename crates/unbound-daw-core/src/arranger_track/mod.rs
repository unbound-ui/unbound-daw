pub mod ops;
pub mod types;
pub mod validate;

pub use ops::{
    apply_arranger_command, load_arranger_track, redo_arranger_record, store_arranger_track,
    undo_arranger_record,
};
pub use types::{
    ARRANGER_TRACK_EXTENSION_KEY, ARRANGER_TRACK_SCHEMA_VERSION_V1, ArrangerCommand,
    ArrangerHistory, ArrangerProjectSnapshot, ArrangerSection, ArrangerSectionId,
    ArrangerSectionKind, ArrangerTrackDocument, ArrangerTrackError, ArrangerUndoRecord,
    DEFAULT_ARRANGER_HISTORY_DEPTH, MAX_ARRANGER_COLOR_INDEX,
};
pub use validate::{validate_arranger_document, validate_color_index, validate_section};
