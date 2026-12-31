pub mod assertion;
pub mod codec;
pub mod evaluator;
pub mod model;
pub mod progress;

#[cfg(test)]
mod tests;

pub const INTERACTIVE_COURSE_EXT_KEY: &str = "interactive_course_pack_v1";

pub use assertion::evaluate_assertion;
pub use codec::{decode_course_progress, encode_course_progress};
pub use evaluator::{evaluate_course, evaluate_step, validate_course_pack};
pub use model::{
    CourseDifficulty, CourseError, CoursePack, CourseProgressState, CourseScoreReport,
    CourseSnapshot, CourseStep, StepAssertion, StepEvaluationResult,
};
pub use progress::{apply_progress, record_hint_used, reset_course_progress};
