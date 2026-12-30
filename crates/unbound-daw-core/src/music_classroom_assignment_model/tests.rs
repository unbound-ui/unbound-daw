use std::collections::{BTreeMap, BTreeSet};

use crate::music_classroom_assignment_model::{
    ASSIGNMENT_SCHEMA_VERSION, AssignmentModelError, AssignmentStatus, ClassroomAssignment,
    ClassroomRole, CriterionScore, RubricCriterion, SubmissionAttempt, SubmissionStatus,
};

fn sample_assignment() -> ClassroomAssignment {
    let mut rubric = BTreeMap::new();
    rubric.insert(
        "rhythm".to_string(),
        RubricCriterion {
            criterion_id: "rhythm".to_string(),
            title: "节奏准确度".to_string(),
            description: "与节拍器起振点的偏差控制".to_string(),
            max_points: 100,
            weight_bps: 6000,
        },
    );
    rubric.insert(
        "pitch".to_string(),
        RubricCriterion {
            criterion_id: "pitch".to_string(),
            title: "音准控制".to_string(),
            description: "长音与音阶转换时的音分稳定性".to_string(),
            max_points: 50,
            weight_bps: 4000,
        },
    );

    let mut scores = BTreeMap::new();
    scores.insert(
        "rhythm".to_string(),
        CriterionScore {
            criterion_id: "rhythm".to_string(),
            awarded_points: 90,
            feedback: "整体稳健，副歌略微抢拍".to_string(),
        },
    );

    let mut tags = BTreeSet::new();
    tags.insert("piano".to_string());
    tags.insert("take-1".to_string());

    let mut submissions = BTreeMap::new();
    submissions.insert(
        "sub-001".to_string(),
        SubmissionAttempt {
            attempt_id: "sub-001".to_string(),
            attempt_index: 1,
            student_id: "stu-alice".to_string(),
            session_fingerprint_hex: "0123456789abcdef".to_string(),
            submitted_at_epoch_s: 1_700_000_000,
            duration_samples: 480_000,
            sample_rate_hz: 48_000,
            status: SubmissionStatus::Submitted,
            scores,
            tags,
        },
    );

    let mut role_overrides = BTreeMap::new();
    role_overrides.insert("ta-bob".to_string(), ClassroomRole::TeachingAssistant);

    ClassroomAssignment {
        schema_version: ASSIGNMENT_SCHEMA_VERSION,
        assignment_id: "assign-101".to_string(),
        course_id: "course-music-1".to_string(),
        title: "C 大调音阶与分解和弦练习".to_string(),
        instructor_id: "prof-chen".to_string(),
        due_at_epoch_s: 1_700_000_500,
        allow_late_submission: true,
        late_penalty_bps_per_day: 500,
        status: AssignmentStatus::Published,
        reference_take_fingerprint_hex: Some("fedcba9876543210".to_string()),
        rubric,
        submissions,
        role_overrides,
    }
}

#[test]
fn canonical_json_roundtrip_and_fnv1a_stability() {
    let original = sample_assignment();
    let json_a = original.canonical_json();
    assert!(json_a.is_ok());
    let Ok(json_a) = json_a else {
        return;
    };

    let decoded = ClassroomAssignment::from_canonical_json(&json_a);
    assert!(decoded.is_ok());
    let Ok(decoded) = decoded else {
        return;
    };

    assert_eq!(original, decoded);
    assert_eq!(decoded.canonical_json(), Ok(json_a));

    let hash_a = original.fnv1a_hex();
    let hash_b = decoded.fnv1a_hex();
    assert!(hash_a.is_ok());
    assert_eq!(hash_a, hash_b);
    if let Ok(hex) = hash_a {
        assert_eq!(hex.len(), 16);
        assert!(hex.chars().all(|ch| ch.is_ascii_hexdigit()));
    }
}

#[test]
fn fnv1a_hex_changes_when_content_changes() {
    let base = sample_assignment();
    let mut modified = sample_assignment();
    modified.title = "G 大调音阶与分解和弦练习".to_string();

    assert_ne!(base.fnv1a_hex(), modified.fnv1a_hex());
}

#[test]
fn validate_rejects_rubric_weight_sum_not_equal_10000_bps() {
    let mut assignment = sample_assignment();
    if let Some(criterion) = assignment.rubric.get_mut("pitch") {
        criterion.weight_bps = 3500;
    }

    assert_eq!(
        assignment.validate(),
        Err(AssignmentModelError::InvalidRubricWeightSum(9500))
    );
}

#[test]
fn validate_and_record_reject_score_exceeding_max_points() {
    let mut assignment = sample_assignment();
    let overflow_score = CriterionScore {
        criterion_id: "pitch".to_string(),
        awarded_points: 51,
        feedback: "超满分测试".to_string(),
    };

    let record_res = assignment.record_criterion_score(
        "sub-001",
        overflow_score.clone(),
        "prof-chen",
        ClassroomRole::Student,
    );
    assert_eq!(
        record_res,
        Err(AssignmentModelError::ScoreExceedsMaxPoints {
            criterion_id: "pitch".to_string(),
            awarded: 51,
            max: 50,
        })
    );

    if let Some(attempt) = assignment.submissions.get_mut("sub-001") {
        attempt.scores.insert("pitch".to_string(), overflow_score);
    }
    assert_eq!(
        assignment.validate(),
        Err(AssignmentModelError::ScoreExceedsMaxPoints {
            criterion_id: "pitch".to_string(),
            awarded: 51,
            max: 50,
        })
    );
}

#[test]
fn non_instructor_cannot_record_criterion_score() {
    let mut assignment = sample_assignment();
    let score = CriterionScore {
        criterion_id: "pitch".to_string(),
        awarded_points: 45,
        feedback: "音准良好".to_string(),
    };

    assert_eq!(
        assignment.record_criterion_score(
            "sub-001",
            score.clone(),
            "stu-alice",
            ClassroomRole::Student,
        ),
        Err(AssignmentModelError::PermissionDenied {
            actor_id: "stu-alice".to_string(),
            required: ClassroomRole::Instructor,
        })
    );

    assert_eq!(
        assignment.record_criterion_score("sub-001", score, "ta-bob", ClassroomRole::Student),
        Err(AssignmentModelError::PermissionDenied {
            actor_id: "ta-bob".to_string(),
            required: ClassroomRole::Instructor,
        })
    );
}

#[test]
fn invalid_status_transition_is_rejected() {
    let mut assignment = sample_assignment();

    let first = assignment.transition_submission_status(
        "sub-001",
        SubmissionStatus::Graded,
        "prof-chen",
        ClassroomRole::Student,
    );
    assert_eq!(first, Ok(()));

    let invalid = assignment.transition_submission_status(
        "sub-001",
        SubmissionStatus::InProgress,
        "stu-alice",
        ClassroomRole::Student,
    );
    assert_eq!(
        invalid,
        Err(AssignmentModelError::InvalidStatusTransition {
            from: SubmissionStatus::Graded,
            to: SubmissionStatus::InProgress,
        })
    );
}

#[test]
fn disallowed_late_submission_is_intercepted() {
    let mut assignment = sample_assignment();
    assignment.allow_late_submission = false;

    if let Some(attempt) = assignment.submissions.get_mut("sub-001") {
        attempt.status = SubmissionStatus::InProgress;
        attempt.submitted_at_epoch_s = assignment.due_at_epoch_s + 3600;
    }

    assert_eq!(
        assignment.transition_submission_status(
            "sub-001",
            SubmissionStatus::LateSubmitted,
            "stu-alice",
            ClassroomRole::Student,
        ),
        Err(AssignmentModelError::LateSubmissionDisallowed)
    );
    assert_eq!(
        assignment.transition_submission_status(
            "sub-001",
            SubmissionStatus::Submitted,
            "stu-alice",
            ClassroomRole::Student,
        ),
        Err(AssignmentModelError::LateSubmissionDisallowed)
    );
    assert_eq!(
        assignment.compute_grade_summary("sub-001"),
        Err(AssignmentModelError::LateSubmissionDisallowed)
    );
}

#[test]
fn grade_summary_calculates_weighted_score_and_late_penalty() {
    let mut assignment = sample_assignment();
    let score = CriterionScore {
        criterion_id: "pitch".to_string(),
        awarded_points: 40,
        feedback: "高音区略偏高".to_string(),
    };
    assert_eq!(
        assignment.record_criterion_score("sub-001", score, "prof-chen", ClassroomRole::Observer),
        Ok(())
    );

    if let Some(attempt) = assignment.submissions.get_mut("sub-001") {
        attempt.submitted_at_epoch_s = assignment.due_at_epoch_s + 86_401;
        attempt.status = SubmissionStatus::LateSubmitted;
    }

    let summary = assignment.compute_grade_summary("sub-001");
    assert!(summary.is_ok());
    if let Ok(summary) = summary {
        assert_eq!(summary.raw_weighted_score_bps, 8600);
        assert_eq!(summary.late_days, 2);
        assert_eq!(summary.penalty_bps, 1000);
        assert_eq!(summary.final_score_bps, 7600);
        assert_eq!(summary.scored_criteria_count, 2);
        assert_eq!(summary.total_criteria_count, 2);
    }
}

#[test]
fn can_perform_respects_instructor_override_and_default_role() {
    let assignment = sample_assignment();
    assert!(assignment.can_perform(
        "prof-chen",
        ClassroomRole::Observer,
        ClassroomRole::Instructor
    ));
    assert!(assignment.can_perform(
        "ta-bob",
        ClassroomRole::Student,
        ClassroomRole::TeachingAssistant
    ));
    assert!(!assignment.can_perform("ta-bob", ClassroomRole::Student, ClassroomRole::Instructor));
    assert!(!assignment.can_perform("guest-01", ClassroomRole::Observer, ClassroomRole::Student));
}
