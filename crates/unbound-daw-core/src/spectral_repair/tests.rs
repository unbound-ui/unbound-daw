use std::fs;
use std::path::Path;

use crate::id::AudioAssetId;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::spectral_repair::error::SpectralRepairError;
use crate::spectral_repair::history::SpectralRepairHistoryStack;
use crate::spectral_repair::operations::{
    active_operations, append_operation, evaluate_restoration_quality, remove_operation,
    reorder_operation, set_operation_enabled, validate_document,
};
use crate::spectral_repair::persistence::{
    content_sha256, document_fnv1a_checksum, load_spectral_repair, remove_spectral_repair,
    save_spectral_repair,
};
use crate::spectral_repair::selection::{
    harmonic_partial_frequencies, point_in_selection, selection_bounding_box, validate_selection,
};
use crate::spectral_repair::types::{
    InterpolationDirection, MAX_HISTORY_SNAPSHOTS, MAX_LASSO_VERTICES, MAX_REPAIR_OPERATIONS,
    RepairOpId, SPECTRAL_REPAIR_EXTENSION_KEY, SpectralRepairDocument, SpectralRepairOpKind,
    SpectralRepairOperation, SpectralSelectionShape, TimeFreqPoint,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    Project::new(
        NonEmptyString::new("Test").expect("name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
        ),
    )
}

fn make_test_doc() -> SpectralRepairDocument {
    SpectralRepairDocument::new(AudioAssetId::new(1), 10_000.0, 48_000, 2048, 512)
}

fn make_rect_op(id: u64, label: &str) -> SpectralRepairOperation {
    SpectralRepairOperation {
        id: RepairOpId(id),
        label: label.to_owned(),
        enabled: true,
        selection: SpectralSelectionShape::Rectangle {
            start_ms: 100.0,
            end_ms: 500.0,
            low_hz: 200.0,
            high_hz: 1_200.0,
        },
        kind: SpectralRepairOpKind::Attenuate {
            gain_db: -18.0,
            feather_ms: 15.0,
        },
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/spectral_repair");
    let files = [
        "mod.rs",
        "error.rs",
        "types.rs",
        "selection.rs",
        "operations.rs",
        "history.rs",
        "persistence.rs",
        "tests.rs",
    ];
    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("unsafe", " "),
        concat!("extern", " "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let non_test_forbidden = [
        concat!(".unwrap", "("),
        concat!(".expect", "("),
        concat!("panic!", "("),
        concat!("todo!", "("),
        concat!("unimplemented!", "("),
    ];

    for name in files {
        let path = dir.join(name);
        let content = fs::read_to_string(&path).expect("read module source");
        for token in global_forbidden {
            assert!(
                !content.contains(token),
                "forbidden token {token:?} found in {name}"
            );
        }
        if name != "tests.rs" {
            for token in non_test_forbidden {
                assert!(
                    !content.contains(token),
                    "forbidden non-test token {token:?} found in {name}"
                );
            }
        }
    }
}

#[test]
fn selection_geometry_validation_and_queries() {
    let rect = SpectralSelectionShape::Rectangle {
        start_ms: 100.0,
        end_ms: 400.0,
        low_hz: 300.0,
        high_hz: 900.0,
    };
    assert!(validate_selection(&rect).is_ok());
    assert!(
        point_in_selection(
            &rect,
            TimeFreqPoint {
                time_ms: 250.0,
                freq_hz: 600.0
            }
        )
        .expect("inside rect")
    );
    assert!(
        !point_in_selection(
            &rect,
            TimeFreqPoint {
                time_ms: 50.0,
                freq_hz: 600.0
            }
        )
        .expect("outside rect")
    );
    assert_eq!(
        selection_bounding_box(&rect).expect("bbox"),
        (100.0, 400.0, 300.0, 900.0)
    );

    let nan_rect = SpectralSelectionShape::Rectangle {
        start_ms: f64::NAN,
        end_ms: 400.0,
        low_hz: 300.0,
        high_hz: 900.0,
    };
    assert!(matches!(
        validate_selection(&nan_rect),
        Err(SpectralRepairError::NonFiniteValue { .. })
    ));

    let inf_rect = SpectralSelectionShape::Rectangle {
        start_ms: 100.0,
        end_ms: f64::INFINITY,
        low_hz: 300.0,
        high_hz: 900.0,
    };
    assert!(matches!(
        validate_selection(&inf_rect),
        Err(SpectralRepairError::NonFiniteValue { .. })
    ));

    let reversed_time = SpectralSelectionShape::Rectangle {
        start_ms: 500.0,
        end_ms: 400.0,
        low_hz: 300.0,
        high_hz: 900.0,
    };
    assert!(matches!(
        validate_selection(&reversed_time),
        Err(SpectralRepairError::InvalidTimeRange { .. })
    ));

    let reversed_freq = SpectralSelectionShape::Rectangle {
        start_ms: 100.0,
        end_ms: 400.0,
        low_hz: 1_200.0,
        high_hz: 900.0,
    };
    assert!(matches!(
        validate_selection(&reversed_freq),
        Err(SpectralRepairError::InvalidFrequencyRange { .. })
    ));

    let lasso = SpectralSelectionShape::FreeLasso {
        vertices: vec![
            TimeFreqPoint {
                time_ms: 100.0,
                freq_hz: 200.0,
            },
            TimeFreqPoint {
                time_ms: 500.0,
                freq_hz: 200.0,
            },
            TimeFreqPoint {
                time_ms: 500.0,
                freq_hz: 1_000.0,
            },
            TimeFreqPoint {
                time_ms: 100.0,
                freq_hz: 1_000.0,
            },
        ],
    };
    assert!(validate_selection(&lasso).is_ok());
    assert!(
        point_in_selection(
            &lasso,
            TimeFreqPoint {
                time_ms: 300.0,
                freq_hz: 600.0
            }
        )
        .expect("inside lasso")
    );
    assert!(
        !point_in_selection(
            &lasso,
            TimeFreqPoint {
                time_ms: 700.0,
                freq_hz: 600.0
            }
        )
        .expect("outside lasso")
    );

    let too_few = SpectralSelectionShape::FreeLasso {
        vertices: vec![
            TimeFreqPoint {
                time_ms: 100.0,
                freq_hz: 200.0,
            },
            TimeFreqPoint {
                time_ms: 200.0,
                freq_hz: 300.0,
            },
        ],
    };
    assert!(matches!(
        validate_selection(&too_few),
        Err(SpectralRepairError::InvalidLassoVertexCount { .. })
    ));

    let mut too_many_vertices = Vec::with_capacity(MAX_LASSO_VERTICES + 1);
    for idx in 0..=MAX_LASSO_VERTICES {
        too_many_vertices.push(TimeFreqPoint {
            time_ms: idx as f64,
            freq_hz: 200.0 + (idx % 50) as f64,
        });
    }
    let too_many = SpectralSelectionShape::FreeLasso {
        vertices: too_many_vertices,
    };
    assert!(matches!(
        validate_selection(&too_many),
        Err(SpectralRepairError::InvalidLassoVertexCount { .. })
    ));

    let comb = SpectralSelectionShape::HarmonicComb {
        start_ms: 0.0,
        end_ms: 1_000.0,
        fundamental_hz: 60.0,
        partial_count: 4,
        bandwidth_cents: 100.0,
    };
    assert!(validate_selection(&comb).is_ok());
    let bands = harmonic_partial_frequencies(60.0, 4, 100.0).expect("harmonic bands");
    assert_eq!(bands.len(), 4);
    assert!(
        point_in_selection(
            &comb,
            TimeFreqPoint {
                time_ms: 500.0,
                freq_hz: 120.0
            }
        )
        .expect("hit 2nd harmonic")
    );
    assert!(
        !point_in_selection(
            &comb,
            TimeFreqPoint {
                time_ms: 500.0,
                freq_hz: 150.0
            }
        )
        .expect("miss between harmonics")
    );

    let invalid_comb = SpectralSelectionShape::HarmonicComb {
        start_ms: 0.0,
        end_ms: 1_000.0,
        fundamental_hz: 5.0,
        partial_count: 0,
        bandwidth_cents: -10.0,
    };
    assert!(matches!(
        validate_selection(&invalid_comb),
        Err(SpectralRepairError::InvalidHarmonicComb { .. })
    ));
}

#[test]
fn non_destructive_operation_stack_and_capacity() {
    let mut doc = make_test_doc();
    let op1 = make_rect_op(1, "hum cut");
    let op2 = SpectralRepairOperation {
        id: RepairOpId(2),
        label: "click interpolate".to_owned(),
        enabled: true,
        selection: SpectralSelectionShape::Rectangle {
            start_ms: 600.0,
            end_ms: 620.0,
            low_hz: 1_000.0,
            high_hz: 8_000.0,
        },
        kind: SpectralRepairOpKind::ReplaceInterpolate {
            direction: InterpolationDirection::Time,
            feather_ms: 2.0,
        },
    };
    append_operation(&mut doc, op1).expect("append op1");
    append_operation(&mut doc, op2).expect("append op2");
    assert_eq!(active_operations(&doc).len(), 2);

    set_operation_enabled(&mut doc, RepairOpId(1), false).expect("disable op1");
    assert_eq!(active_operations(&doc).len(), 1);

    reorder_operation(&mut doc, RepairOpId(2), 0).expect("reorder op2");
    assert_eq!(doc.operations[0].id, RepairOpId(2));

    let removed = remove_operation(&mut doc, RepairOpId(1)).expect("remove op1");
    assert_eq!(removed.id, RepairOpId(1));
    assert_eq!(doc.operations.len(), 1);

    let mut full_doc = make_test_doc();
    for idx in 1..=(MAX_REPAIR_OPERATIONS as u64) {
        append_operation(&mut full_doc, make_rect_op(idx, "op")).expect("fill capacity");
    }
    assert!(matches!(
        append_operation(&mut full_doc, make_rect_op(9_999, "overflow")),
        Err(SpectralRepairError::OperationCapacityExceeded { .. })
    ));
    assert!(validate_document(&full_doc).is_ok());
}

#[test]
fn history_stack_roundtrip_and_fifo_truncation() {
    let initial = make_test_doc();
    let mut stack = SpectralRepairHistoryStack::new(initial).expect("new history");
    for step in 1..=100_u64 {
        let mut next = make_test_doc();
        append_operation(&mut next, make_rect_op(step, "step")).expect("append step");
        stack
            .commit(format!("修复步骤 {step}"), next)
            .expect("commit step");
    }
    assert_eq!(stack.entries().len(), MAX_HISTORY_SNAPSHOTS);
    assert!(stack.can_undo());
    assert!(!stack.can_redo());

    let mut undo_count = 0_usize;
    while stack.undo().is_some() {
        undo_count += 1;
    }
    assert_eq!(undo_count, MAX_HISTORY_SNAPSHOTS - 1);
    assert!(!stack.can_undo());
    assert!(stack.can_redo());

    let mut redo_count = 0_usize;
    while stack.redo().is_some() {
        redo_count += 1;
    }
    assert_eq!(redo_count, MAX_HISTORY_SNAPSHOTS - 1);
    assert_eq!(
        stack.current().expect("current").operations[0].id,
        RepairOpId(100)
    );

    let jumped = stack.jump_to(0).expect("jump to oldest");
    assert_eq!(
        jumped.operations[0].id,
        RepairOpId((100 - MAX_HISTORY_SNAPSHOTS + 1) as u64)
    );
    assert!(matches!(
        stack.jump_to(999),
        Err(SpectralRepairError::HistoryIndexOutOfBounds { .. })
    ));
}

#[test]
fn persistence_roundtrip_checksum_and_tamper_detection() {
    let mut project = make_test_project();
    let mut doc = make_test_doc();
    append_operation(&mut doc, make_rect_op(1, "de-hum")).expect("append op");

    let c1 = document_fnv1a_checksum(&doc).expect("checksum 1");
    let c2 = document_fnv1a_checksum(&doc).expect("checksum 2");
    assert_eq!(c1, c2);

    let h1 = content_sha256(&doc).expect("sha256 1");
    let h2 = content_sha256(&doc).expect("sha256 2");
    assert_eq!(h1, h2);
    assert_eq!(h1.len(), 64);

    let mut neg_zero_doc = doc.clone();
    neg_zero_doc.operations[0].selection = SpectralSelectionShape::Rectangle {
        start_ms: 100.0,
        end_ms: 500.0,
        low_hz: 200.0,
        high_hz: 1_200.0,
    };
    neg_zero_doc.operations[0].kind = SpectralRepairOpKind::Attenuate {
        gain_db: -0.0,
        feather_ms: -0.0,
    };
    let mut pos_zero_doc = neg_zero_doc.clone();
    pos_zero_doc.operations[0].kind = SpectralRepairOpKind::Attenuate {
        gain_db: 0.0,
        feather_ms: 0.0,
    };
    assert_eq!(
        document_fnv1a_checksum(&neg_zero_doc).expect("neg zero checksum"),
        document_fnv1a_checksum(&pos_zero_doc).expect("pos zero checksum")
    );

    let saved_checksum = save_spectral_repair(&mut project, &doc).expect("save");
    assert_eq!(saved_checksum, c1);
    let loaded = load_spectral_repair(&project)
        .expect("load")
        .expect("present");
    assert_eq!(loaded, doc);

    if let Some(entry) = project.extra_fields.get_mut(SPECTRAL_REPAIR_EXTENSION_KEY) {
        entry["document"]["duration_ms"] = serde_json::json!(99_999.0);
    }
    assert!(matches!(
        load_spectral_repair(&project),
        Err(SpectralRepairError::ChecksumMismatch { .. })
    ));

    assert!(remove_spectral_repair(&mut project));
    assert!(
        load_spectral_repair(&project)
            .expect("after remove")
            .is_none()
    );
}

#[test]
fn restoration_quality_metrics_verification() {
    let mut doc = make_test_doc();
    append_operation(&mut doc, make_rect_op(1, "denoise")).expect("append op");

    let reference = vec![0.0, 1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0];
    let noisy = vec![0.5, 1.5, -0.5, -0.5, 0.5, 1.5, -0.5, -0.5];
    let restored = vec![0.05, 0.98, -0.02, -0.97, 0.04, 0.99, -0.03, -0.98];

    let metrics =
        evaluate_restoration_quality(&doc, &reference, &noisy, &restored).expect("metrics");
    assert!(metrics.snr_after_db > metrics.snr_before_db);
    assert!(metrics.snr_improvement_db > 15.0);
    assert!(metrics.transient_preservation_ratio > 0.9);
    assert!(metrics.modified_tf_area_ratio > 0.0 && metrics.modified_tf_area_ratio < 1.0);
    assert_eq!(metrics.active_operation_count, 1);
}
