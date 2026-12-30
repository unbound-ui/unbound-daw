use std::collections::{BTreeMap, BTreeSet};

use crate::timeline_review_annotation_model::{
    ANNOTATION_SCHEMA_VERSION, AnchorScope, AnnotationCategory, AnnotationDocument,
    AnnotationModelError, AnnotationReply, AnnotationStatus, MAX_ANNOTATIONS_PER_DOC,
    MAX_REPLIES_PER_THREAD, TimelineAnchor, TimelineAnnotation,
};

fn base_doc() -> AnnotationDocument {
    AnnotationDocument {
        schema_version: ANNOTATION_SCHEMA_VERSION,
        assignment_id: "assign-01".to_string(),
        submission_id: "sub-01".to_string(),
        sample_rate_hz: 48_000,
        annotations: BTreeMap::new(),
    }
}

fn sample_annotation(
    id: &str,
    start: u64,
    end: u64,
    category: AnnotationCategory,
    status: AnnotationStatus,
    severity: u8,
) -> TimelineAnnotation {
    let mut tags = BTreeSet::new();
    tags.insert("练习".to_string());
    TimelineAnnotation {
        annotation_id: id.to_string(),
        anchor: TimelineAnchor {
            start_sample: start,
            end_sample: end,
            bar_index: 2,
            beat_milli: 500,
            scope: AnchorScope::Track { track_index: 1 },
        },
        author_id: "teacher-01".to_string(),
        author_is_instructor: true,
        category,
        status,
        severity_level: severity,
        quick_stamp_code: Some("timing_rush".to_string()),
        message: "此处起振略偏早".to_string(),
        created_at_epoch_s: 1_700_000_000,
        updated_at_epoch_s: 1_700_000_000,
        tags,
        replies: Vec::new(),
    }
}

#[test]
fn validate_rejects_invalid_header_fields() {
    let mut bad_ver = base_doc();
    bad_ver.schema_version = 99;
    assert_eq!(
        bad_ver.validate(),
        Err(AnnotationModelError::InvalidSchemaVersion(99))
    );

    let mut bad_id = base_doc();
    bad_id.assignment_id = "   ".to_string();
    assert_eq!(
        bad_id.validate(),
        Err(AnnotationModelError::EmptyIdentifier)
    );

    let mut bad_sr = base_doc();
    bad_sr.sample_rate_hz = 0;
    assert_eq!(
        bad_sr.validate(),
        Err(AnnotationModelError::InvalidSampleRate(0))
    );
}

#[test]
fn anchor_bounds_severity_and_duplicate_id_are_enforced() {
    let mut doc = base_doc();
    let bad_range = sample_annotation(
        "a1",
        500,
        100,
        AnnotationCategory::Timing,
        AnnotationStatus::Open,
        2,
    );
    assert_eq!(
        doc.insert_annotation(bad_range),
        Err(AnnotationModelError::InvalidAnchorRange {
            start_sample: 500,
            end_sample: 100,
        })
    );

    let bad_severity = sample_annotation(
        "a2",
        100,
        200,
        AnnotationCategory::Pitch,
        AnnotationStatus::Open,
        6,
    );
    assert_eq!(
        doc.insert_annotation(bad_severity),
        Err(AnnotationModelError::InvalidSeverity(6))
    );

    let zero_len = sample_annotation(
        "a3",
        100,
        100,
        AnnotationCategory::Timing,
        AnnotationStatus::Open,
        5,
    );
    assert_eq!(doc.insert_annotation(zero_len.clone()), Ok(()));
    assert_eq!(
        doc.insert_annotation(zero_len),
        Err(AnnotationModelError::DuplicateAnnotation("a3".to_string()))
    );
    assert_eq!(doc.validate(), Ok(()));
}

#[test]
fn document_and_reply_limits_are_enforced() {
    let mut doc = base_doc();
    for idx in 0..MAX_ANNOTATIONS_PER_DOC {
        let id = format!("ann-{idx}");
        let item = sample_annotation(
            &id,
            idx as u64,
            idx as u64,
            AnnotationCategory::General,
            AnnotationStatus::Open,
            0,
        );
        assert_eq!(doc.insert_annotation(item), Ok(()));
    }
    let overflow = sample_annotation(
        "ann-overflow",
        0,
        0,
        AnnotationCategory::General,
        AnnotationStatus::Open,
        0,
    );
    assert_eq!(
        doc.insert_annotation(overflow),
        Err(AnnotationModelError::DocumentLimitExceeded(
            MAX_ANNOTATIONS_PER_DOC + 1
        ))
    );

    for idx in 0..MAX_REPLIES_PER_THREAD {
        let reply = AnnotationReply {
            reply_id: format!("r-{idx}"),
            author_id: "student-01".to_string(),
            author_is_instructor: false,
            created_at_epoch_s: 1_700_000_010 + idx as u64,
            body: "收到".to_string(),
        };
        assert_eq!(doc.append_reply("ann-0", reply), Ok(()));
    }
    let reply_overflow = AnnotationReply {
        reply_id: "r-overflow".to_string(),
        author_id: "student-01".to_string(),
        author_is_instructor: false,
        created_at_epoch_s: 1_700_001_000,
        body: "超出".to_string(),
    };
    assert_eq!(
        doc.append_reply("ann-0", reply_overflow),
        Err(AnnotationModelError::ReplyLimitExceeded(
            MAX_REPLIES_PER_THREAD + 1
        ))
    );
}

#[test]
fn status_transitions_and_reply_lookup_work() {
    let mut doc = base_doc();
    let item = sample_annotation(
        "a1",
        0,
        100,
        AnnotationCategory::Dynamics,
        AnnotationStatus::Open,
        3,
    );
    assert_eq!(doc.insert_annotation(item), Ok(()));
    assert_eq!(
        doc.set_status("missing", AnnotationStatus::Resolved, 1_700_000_020),
        Err(AnnotationModelError::UnknownAnnotation(
            "missing".to_string()
        ))
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Open, 1_700_000_020),
        Err(AnnotationModelError::InvalidStatusTransition {
            from: AnnotationStatus::Open,
            to: AnnotationStatus::Open,
        })
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Acknowledged, 1_700_000_020),
        Ok(())
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Resolved, 1_700_000_030),
        Ok(())
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Acknowledged, 1_700_000_040),
        Err(AnnotationModelError::InvalidStatusTransition {
            from: AnnotationStatus::Resolved,
            to: AnnotationStatus::Acknowledged,
        })
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Archived, 1_700_000_050),
        Ok(())
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Resolved, 1_700_000_060),
        Err(AnnotationModelError::InvalidStatusTransition {
            from: AnnotationStatus::Archived,
            to: AnnotationStatus::Resolved,
        })
    );
    assert_eq!(
        doc.set_status("a1", AnnotationStatus::Open, 1_700_000_070),
        Ok(())
    );
}

#[test]
fn query_range_filters_overlap_category_and_open_status() {
    let mut doc = base_doc();
    assert_eq!(
        doc.insert_annotation(sample_annotation(
            "a1",
            100,
            300,
            AnnotationCategory::Timing,
            AnnotationStatus::Open,
            2,
        )),
        Ok(())
    );
    assert_eq!(
        doc.insert_annotation(sample_annotation(
            "a2",
            250,
            400,
            AnnotationCategory::Timing,
            AnnotationStatus::Resolved,
            1,
        )),
        Ok(())
    );
    assert_eq!(
        doc.insert_annotation(sample_annotation(
            "a3",
            350,
            500,
            AnnotationCategory::Pitch,
            AnnotationStatus::Open,
            4,
        )),
        Ok(())
    );
    assert_eq!(
        doc.insert_annotation(sample_annotation(
            "a4",
            800,
            900,
            AnnotationCategory::Timing,
            AnnotationStatus::Open,
            1,
        )),
        Ok(())
    );

    let overlap_all: Vec<&str> = doc
        .query_range(200, 360, None, false)
        .into_iter()
        .map(|item| item.annotation_id.as_str())
        .collect();
    assert_eq!(overlap_all, vec!["a1", "a2", "a3"]);

    let timing_open: Vec<&str> = doc
        .query_range(200, 360, Some(AnnotationCategory::Timing), true)
        .into_iter()
        .map(|item| item.annotation_id.as_str())
        .collect();
    assert_eq!(timing_open, vec!["a1"]);

    assert!(doc.query_range(500, 100, None, false).is_empty());
}

#[test]
fn diff_against_detects_added_removed_modified_and_newly_resolved() {
    let mut previous = base_doc();
    assert_eq!(
        previous.insert_annotation(sample_annotation(
            "keep",
            10,
            20,
            AnnotationCategory::General,
            AnnotationStatus::Open,
            1,
        )),
        Ok(())
    );
    assert_eq!(
        previous.insert_annotation(sample_annotation(
            "resolve-me",
            30,
            40,
            AnnotationCategory::Pitch,
            AnnotationStatus::Open,
            3,
        )),
        Ok(())
    );
    assert_eq!(
        previous.insert_annotation(sample_annotation(
            "removed",
            50,
            60,
            AnnotationCategory::Tone,
            AnnotationStatus::Acknowledged,
            2,
        )),
        Ok(())
    );

    let mut current = base_doc();
    assert_eq!(
        current.insert_annotation(sample_annotation(
            "keep",
            10,
            20,
            AnnotationCategory::General,
            AnnotationStatus::Open,
            1,
        )),
        Ok(())
    );
    assert_eq!(
        current.insert_annotation(sample_annotation(
            "resolve-me",
            30,
            40,
            AnnotationCategory::Pitch,
            AnnotationStatus::Resolved,
            3,
        )),
        Ok(())
    );
    assert_eq!(
        current.insert_annotation(sample_annotation(
            "added",
            70,
            80,
            AnnotationCategory::Praise,
            AnnotationStatus::Open,
            0,
        )),
        Ok(())
    );

    let diff = current.diff_against(&previous);
    assert_eq!(diff.added_ids, BTreeSet::from(["added".to_string()]));
    assert_eq!(diff.removed_ids, BTreeSet::from(["removed".to_string()]));
    assert_eq!(
        diff.modified_ids,
        BTreeSet::from(["resolve-me".to_string()])
    );
    assert_eq!(
        diff.newly_resolved_ids,
        BTreeSet::from(["resolve-me".to_string()])
    );
}

#[test]
fn canonical_json_roundtrip_and_fnv1a_hex_are_stable() {
    let mut doc = base_doc();
    let mut ann_b = sample_annotation(
        "b-note",
        200,
        400,
        AnnotationCategory::Articulation,
        AnnotationStatus::Open,
        3,
    );
    ann_b.anchor.scope = AnchorScope::Region {
        track_index: 2,
        region_id_hash: 0x1234_5678_9abc_def0,
    };
    let mut ann_a = sample_annotation(
        "a-note",
        0,
        120,
        AnnotationCategory::Arrangement,
        AnnotationStatus::Acknowledged,
        1,
    );
    ann_a.anchor.scope = AnchorScope::Global;

    assert_eq!(doc.insert_annotation(ann_b), Ok(()));
    assert_eq!(doc.insert_annotation(ann_a), Ok(()));
    assert_eq!(
        doc.append_reply(
            "a-note",
            AnnotationReply {
                reply_id: "r1".to_string(),
                author_id: "student-01".to_string(),
                author_is_instructor: false,
                created_at_epoch_s: 1_700_000_123,
                body: "已修正第二小节强拍".to_string(),
            },
        ),
        Ok(())
    );

    let json_1 = doc.canonical_json();
    assert!(json_1.is_ok());
    let Ok(encoded_1) = json_1 else {
        return;
    };
    let decoded = AnnotationDocument::from_canonical_json(&encoded_1);
    assert_eq!(decoded, Ok(doc.clone()));
    let Ok(roundtrip_doc) = decoded else {
        return;
    };
    assert_eq!(roundtrip_doc.canonical_json(), Ok(encoded_1.clone()));

    let hash_1 = doc.fnv1a_hex();
    let hash_2 = roundtrip_doc.fnv1a_hex();
    assert_eq!(hash_1, hash_2);
    if let Ok(hex) = hash_1 {
        assert_eq!(hex.len(), 16);
        assert!(
            hex.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }

    assert!(matches!(
        AnnotationDocument::from_canonical_json("{not valid json"),
        Err(AnnotationModelError::MalformedJson(_))
    ));
}
