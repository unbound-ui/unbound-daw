pub mod budget;
pub mod clip_window;
pub mod outline;
pub mod revision_delta;
pub mod schema;
pub mod track_slice;
pub mod types;

#[cfg(test)]
mod tests;

pub use budget::{
    BudgetedPage, DEFAULT_RESPONSE_BUDGET_BYTES, MAX_RESPONSE_BUDGET_BYTES,
    MIN_RESPONSE_BUDGET_BYTES, ResponseByteBudget, paginate_with_budget,
};
pub use clip_window::query_clip_window;
pub use outline::query_project_outline;
pub use revision_delta::query_revision_delta;
pub use schema::tiered_query_tool_descriptors;
pub use track_slice::query_track_slice;
pub use types::{
    AudioClipWindowItem, AutomationPointWindowItem, BusOutlineNode, ClipHeaderSummary,
    ClipWindowItem, ClipWindowQuery, DeltaEntityKind, DeltaEntityRecord, MidiClipWindowItem,
    MidiNoteWindowItem, PatchParamSummary, ProjectOutline, RevisionDeltaPage, RevisionDeltaQuery,
    SandboxSlotBadge, TieredQueryError, TrackProjectionMask, TrackSliceFilter, TrackSliceItem,
    TrackSliceQuery,
};
