pub mod codec;
pub mod types;

#[cfg(test)]
mod tests;

pub use types::{
    ASSIGNMENT_SCHEMA_VERSION, AssignmentModelError, AssignmentStatus, ClassroomAssignment,
    ClassroomRole, CriterionScore, GradeSummary, MAX_ASSIGNMENT_TEXT_BYTES, MAX_RUBRIC_CRITERIA,
    MAX_SUBMISSION_ATTEMPTS, RubricCriterion, SubmissionAttempt, SubmissionStatus,
};
