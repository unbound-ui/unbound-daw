pub mod engine;

#[cfg(test)]
mod tests;

pub use engine::{
    AuditionSource, ClassroomPracticeEvalDsp, DEFAULT_AUDITION_XFADE_MS, MAX_EVAL_BLOCK_FRAMES,
    PracticeEvalConfig, PracticeEvalDspError, PracticeEvalTelemetry,
};
