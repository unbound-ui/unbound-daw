use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ASSIGNMENT_SCHEMA_VERSION: u32 = 1;
pub const MAX_RUBRIC_CRITERIA: usize = 32;
pub const MAX_SUBMISSION_ATTEMPTS: usize = 64;
pub const MAX_ASSIGNMENT_TEXT_BYTES: usize = 4096;

const FULL_WEIGHT_BPS: u32 = 10_000;
const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClassroomRole {
    Instructor,
    TeachingAssistant,
    Student,
    Observer,
}

impl ClassroomRole {
    fn rank(self) -> u8 {
        match self {
            Self::Observer => 0,
            Self::Student => 1,
            Self::TeachingAssistant => 2,
            Self::Instructor => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AssignmentStatus {
    Draft,
    Published,
    Closed,
    Archived,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SubmissionStatus {
    InProgress,
    Submitted,
    NeedsRevision,
    Graded,
    LateSubmitted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RubricCriterion {
    pub criterion_id: String,
    pub title: String,
    pub description: String,
    pub max_points: u16,
    pub weight_bps: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CriterionScore {
    pub criterion_id: String,
    pub awarded_points: u16,
    pub feedback: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmissionAttempt {
    pub attempt_id: String,
    pub attempt_index: u32,
    pub student_id: String,
    pub session_fingerprint_hex: String,
    pub submitted_at_epoch_s: u64,
    pub duration_samples: u64,
    pub sample_rate_hz: u32,
    pub status: SubmissionStatus,
    pub scores: BTreeMap<String, CriterionScore>,
    pub tags: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassroomAssignment {
    pub schema_version: u32,
    pub assignment_id: String,
    pub course_id: String,
    pub title: String,
    pub instructor_id: String,
    pub due_at_epoch_s: u64,
    pub allow_late_submission: bool,
    pub late_penalty_bps_per_day: u16,
    pub status: AssignmentStatus,
    pub reference_take_fingerprint_hex: Option<String>,
    pub rubric: BTreeMap<String, RubricCriterion>,
    pub submissions: BTreeMap<String, SubmissionAttempt>,
    pub role_overrides: BTreeMap<String, ClassroomRole>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GradeSummary {
    pub raw_weighted_score_bps: u32,
    pub late_days: u32,
    pub penalty_bps: u32,
    pub final_score_bps: u32,
    pub scored_criteria_count: usize,
    pub total_criteria_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AssignmentModelError {
    #[error("标识符不能为空")]
    EmptyIdentifier,
    #[error("不支持的模式版本：{0}")]
    InvalidSchemaVersion(u32),
    #[error("无效的采样率：{0} Hz")]
    InvalidSampleRate(u32),
    #[error("评分量规条目数超出上限：{0}")]
    RubricLimitExceeded(usize),
    #[error("评分量规权重之和必须等于 10000 bps，当前为：{0} bps")]
    InvalidRubricWeightSum(u32),
    #[error("评分项 {criterion_id} 得分超出满分：{awarded} > {max}")]
    ScoreExceedsMaxPoints {
        criterion_id: String,
        awarded: u16,
        max: u16,
    },
    #[error("未知的评分项：{0}")]
    UnknownCriterion(String),
    #[error("未知的提交记录：{0}")]
    UnknownSubmission(String),
    #[error("提交版本数量超出上限：{0}")]
    AttemptLimitExceeded(usize),
    #[error("操作者 {actor_id} 权限不足，需要角色：{required:?}")]
    PermissionDenied {
        actor_id: String,
        required: ClassroomRole,
    },
    #[error("非法提交状态迁移：{from:?} -> {to:?}")]
    InvalidStatusTransition {
        from: SubmissionStatus,
        to: SubmissionStatus,
    },
    #[error("字段 {field} 文本长度超出上限：{len} 字节")]
    TextTooLong { field: &'static str, len: usize },
    #[error("当前作业不允许迟交")]
    LateSubmissionDisallowed,
    #[error("JSON 编解码失败：{0}")]
    MalformedJson(String),
}

fn ensure_non_empty(value: &str) -> Result<(), AssignmentModelError> {
    if value.trim().is_empty() {
        return Err(AssignmentModelError::EmptyIdentifier);
    }
    Ok(())
}

fn ensure_text_len(field: &'static str, value: &str) -> Result<(), AssignmentModelError> {
    if value.len() > MAX_ASSIGNMENT_TEXT_BYTES {
        return Err(AssignmentModelError::TextTooLong {
            field,
            len: value.len(),
        });
    }
    Ok(())
}

fn is_transition_allowed(from: SubmissionStatus, to: SubmissionStatus) -> bool {
    matches!(
        (from, to),
        (SubmissionStatus::InProgress, SubmissionStatus::Submitted)
            | (
                SubmissionStatus::InProgress,
                SubmissionStatus::LateSubmitted
            )
            | (SubmissionStatus::Submitted, SubmissionStatus::NeedsRevision)
            | (SubmissionStatus::Submitted, SubmissionStatus::Graded)
            | (
                SubmissionStatus::LateSubmitted,
                SubmissionStatus::NeedsRevision
            )
            | (SubmissionStatus::LateSubmitted, SubmissionStatus::Graded)
            | (
                SubmissionStatus::NeedsRevision,
                SubmissionStatus::InProgress
            )
            | (SubmissionStatus::NeedsRevision, SubmissionStatus::Submitted)
            | (
                SubmissionStatus::NeedsRevision,
                SubmissionStatus::LateSubmitted
            )
    )
}

fn required_role_for_transition(next: SubmissionStatus) -> ClassroomRole {
    match next {
        SubmissionStatus::InProgress
        | SubmissionStatus::Submitted
        | SubmissionStatus::LateSubmitted => ClassroomRole::Student,
        SubmissionStatus::NeedsRevision | SubmissionStatus::Graded => ClassroomRole::Instructor,
    }
}

impl ClassroomAssignment {
    pub fn validate(&self) -> Result<(), AssignmentModelError> {
        if self.schema_version != ASSIGNMENT_SCHEMA_VERSION {
            return Err(AssignmentModelError::InvalidSchemaVersion(
                self.schema_version,
            ));
        }

        ensure_non_empty(&self.assignment_id)?;
        ensure_non_empty(&self.course_id)?;
        ensure_non_empty(&self.title)?;
        ensure_non_empty(&self.instructor_id)?;

        ensure_text_len("assignment_id", &self.assignment_id)?;
        ensure_text_len("course_id", &self.course_id)?;
        ensure_text_len("title", &self.title)?;
        ensure_text_len("instructor_id", &self.instructor_id)?;
        if let Some(fp) = &self.reference_take_fingerprint_hex {
            ensure_text_len("reference_take_fingerprint_hex", fp)?;
        }

        if self.rubric.len() > MAX_RUBRIC_CRITERIA {
            return Err(AssignmentModelError::RubricLimitExceeded(self.rubric.len()));
        }

        let mut weight_sum: u32 = 0;
        for (key, criterion) in &self.rubric {
            ensure_non_empty(key)?;
            ensure_non_empty(&criterion.criterion_id)?;
            ensure_non_empty(&criterion.title)?;
            ensure_text_len("criterion_id", &criterion.criterion_id)?;
            ensure_text_len("criterion_title", &criterion.title)?;
            ensure_text_len("criterion_description", &criterion.description)?;
            if criterion.criterion_id != *key {
                return Err(AssignmentModelError::UnknownCriterion(
                    criterion.criterion_id.clone(),
                ));
            }
            weight_sum = weight_sum.saturating_add(u32::from(criterion.weight_bps));
        }

        if weight_sum != FULL_WEIGHT_BPS {
            return Err(AssignmentModelError::InvalidRubricWeightSum(weight_sum));
        }

        if self.submissions.len() > MAX_SUBMISSION_ATTEMPTS {
            return Err(AssignmentModelError::AttemptLimitExceeded(
                self.submissions.len(),
            ));
        }

        for (submission_id, attempt) in &self.submissions {
            ensure_non_empty(submission_id)?;
            ensure_non_empty(&attempt.attempt_id)?;
            ensure_non_empty(&attempt.student_id)?;
            ensure_text_len("attempt_id", &attempt.attempt_id)?;
            ensure_text_len("student_id", &attempt.student_id)?;
            ensure_text_len("session_fingerprint_hex", &attempt.session_fingerprint_hex)?;

            if attempt.attempt_id != *submission_id {
                return Err(AssignmentModelError::UnknownSubmission(
                    attempt.attempt_id.clone(),
                ));
            }
            if attempt.sample_rate_hz == 0 {
                return Err(AssignmentModelError::InvalidSampleRate(
                    attempt.sample_rate_hz,
                ));
            }

            let is_late = attempt.status == SubmissionStatus::LateSubmitted
                || (attempt.status != SubmissionStatus::InProgress
                    && attempt.submitted_at_epoch_s > self.due_at_epoch_s);
            if is_late && !self.allow_late_submission {
                return Err(AssignmentModelError::LateSubmissionDisallowed);
            }

            for tag in &attempt.tags {
                ensure_text_len("submission_tag", tag)?;
            }

            for (criterion_id, score) in &attempt.scores {
                ensure_non_empty(criterion_id)?;
                ensure_non_empty(&score.criterion_id)?;
                ensure_text_len("score_feedback", &score.feedback)?;
                if score.criterion_id != *criterion_id {
                    return Err(AssignmentModelError::UnknownCriterion(
                        score.criterion_id.clone(),
                    ));
                }
                let Some(criterion) = self.rubric.get(criterion_id) else {
                    return Err(AssignmentModelError::UnknownCriterion(criterion_id.clone()));
                };
                if score.awarded_points > criterion.max_points {
                    return Err(AssignmentModelError::ScoreExceedsMaxPoints {
                        criterion_id: criterion_id.clone(),
                        awarded: score.awarded_points,
                        max: criterion.max_points,
                    });
                }
            }
        }

        for actor_id in self.role_overrides.keys() {
            ensure_non_empty(actor_id)?;
            ensure_text_len("role_override_actor_id", actor_id)?;
        }

        Ok(())
    }

    pub fn can_perform(
        &self,
        actor_id: &str,
        default_role: ClassroomRole,
        required: ClassroomRole,
    ) -> bool {
        let effective_role = if actor_id == self.instructor_id {
            ClassroomRole::Instructor
        } else if let Some(override_role) = self.role_overrides.get(actor_id) {
            *override_role
        } else {
            default_role
        };
        effective_role.rank() >= required.rank()
    }

    pub fn transition_submission_status(
        &mut self,
        submission_id: &str,
        next: SubmissionStatus,
        actor_id: &str,
        default_role: ClassroomRole,
    ) -> Result<(), AssignmentModelError> {
        let required = required_role_for_transition(next);
        if !self.can_perform(actor_id, default_role, required) {
            return Err(AssignmentModelError::PermissionDenied {
                actor_id: actor_id.to_string(),
                required,
            });
        }

        let allow_late = self.allow_late_submission;
        let due_at = self.due_at_epoch_s;

        let Some(attempt) = self.submissions.get_mut(submission_id) else {
            return Err(AssignmentModelError::UnknownSubmission(
                submission_id.to_string(),
            ));
        };

        let from = attempt.status;
        if !is_transition_allowed(from, next) {
            return Err(AssignmentModelError::InvalidStatusTransition { from, to: next });
        }

        if next == SubmissionStatus::LateSubmitted && !allow_late {
            return Err(AssignmentModelError::LateSubmissionDisallowed);
        }

        if next == SubmissionStatus::Submitted
            && attempt.submitted_at_epoch_s > due_at
            && !allow_late
        {
            return Err(AssignmentModelError::LateSubmissionDisallowed);
        }

        attempt.status = next;
        Ok(())
    }

    pub fn record_criterion_score(
        &mut self,
        submission_id: &str,
        score: CriterionScore,
        actor_id: &str,
        default_role: ClassroomRole,
    ) -> Result<(), AssignmentModelError> {
        let required = ClassroomRole::Instructor;
        if !self.can_perform(actor_id, default_role, required) {
            return Err(AssignmentModelError::PermissionDenied {
                actor_id: actor_id.to_string(),
                required,
            });
        }

        ensure_non_empty(&score.criterion_id)?;
        ensure_text_len("score_feedback", &score.feedback)?;

        let Some(criterion) = self.rubric.get(&score.criterion_id) else {
            return Err(AssignmentModelError::UnknownCriterion(score.criterion_id));
        };

        if score.awarded_points > criterion.max_points {
            return Err(AssignmentModelError::ScoreExceedsMaxPoints {
                criterion_id: score.criterion_id,
                awarded: score.awarded_points,
                max: criterion.max_points,
            });
        }

        let Some(attempt) = self.submissions.get_mut(submission_id) else {
            return Err(AssignmentModelError::UnknownSubmission(
                submission_id.to_string(),
            ));
        };

        attempt.scores.insert(score.criterion_id.clone(), score);
        Ok(())
    }

    pub fn compute_grade_summary(
        &self,
        submission_id: &str,
    ) -> Result<GradeSummary, AssignmentModelError> {
        let Some(attempt) = self.submissions.get(submission_id) else {
            return Err(AssignmentModelError::UnknownSubmission(
                submission_id.to_string(),
            ));
        };

        let mut weighted_acc: u64 = 0;
        let mut scored_criteria_count: usize = 0;
        let total_criteria_count = self.rubric.len();

        for (criterion_id, criterion) in &self.rubric {
            if let Some(score) = attempt.scores.get(criterion_id) {
                if score.awarded_points > criterion.max_points {
                    return Err(AssignmentModelError::ScoreExceedsMaxPoints {
                        criterion_id: criterion_id.clone(),
                        awarded: score.awarded_points,
                        max: criterion.max_points,
                    });
                }
                scored_criteria_count = scored_criteria_count.saturating_add(1);
                if criterion.max_points > 0 {
                    let contribution = u64::from(score.awarded_points)
                        .saturating_mul(u64::from(criterion.weight_bps))
                        / u64::from(criterion.max_points);
                    weighted_acc = weighted_acc.saturating_add(contribution);
                }
            }
        }

        let raw_weighted_score_bps = weighted_acc.min(u64::from(FULL_WEIGHT_BPS)) as u32;

        let late_days = if attempt.submitted_at_epoch_s > self.due_at_epoch_s {
            if !self.allow_late_submission {
                return Err(AssignmentModelError::LateSubmissionDisallowed);
            }
            let late_seconds = attempt
                .submitted_at_epoch_s
                .saturating_sub(self.due_at_epoch_s);
            let days = late_seconds.div_ceil(SECONDS_PER_DAY);
            days.min(u64::from(u32::MAX)) as u32
        } else {
            0
        };

        let penalty_bps = late_days
            .saturating_mul(u32::from(self.late_penalty_bps_per_day))
            .min(raw_weighted_score_bps);
        let final_score_bps = raw_weighted_score_bps.saturating_sub(penalty_bps);

        Ok(GradeSummary {
            raw_weighted_score_bps,
            late_days,
            penalty_bps,
            final_score_bps,
            scored_criteria_count,
            total_criteria_count,
        })
    }
}
