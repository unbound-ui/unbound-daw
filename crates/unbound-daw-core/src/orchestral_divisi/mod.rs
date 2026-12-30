pub mod auditor;
pub mod model;
pub mod splitter;

#[cfg(test)]
mod tests;

pub use auditor::{
    DEFAULT_CROSSING_MIN_DURATION_TICKS, DENSE_CLUSTER_MIN_VOICES,
    LOW_INTERVAL_LIMIT_CEILING_PITCH, audit_orchestral_voicing,
};
pub use model::{
    ConflictSeverity, DivisiAssignedNote, DivisiError, DivisiSplitResult, DivisiStrategy,
    DivisiVoiceLeadingWeights, DivisiVoiceTarget, MAX_DIVISI_TARGETS, VoicingConflict,
    VoicingConflictKind,
};
pub use splitter::{
    RealtimeDivisiSolver, RealtimeSliceNote, split_chord_texture, split_chord_texture_with_weights,
};
