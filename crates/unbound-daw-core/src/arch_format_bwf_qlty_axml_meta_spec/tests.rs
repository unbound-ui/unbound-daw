use super::{
    AxmlChunkSpec, AxmlFormat, BwfChunkKind, BwfMetaError, BwfMetaPolicy, BwfMetaSpec,
    QltyChannelSummary, QltyChunkSpec, QltyEvent, QltyEventType, QltyOrigin, QltySeverity,
    aligned_riff_chunk_size, requires_rf64, sample_to_milliseconds, validate_axml_chunk,
    validate_bwf_meta, validate_qlty_chunk,
};

fn sample_event(
    event_id: u32,
    start_sample: u64,
    end_sample: u64,
    channel: Option<u16>,
) -> QltyEvent {
    QltyEvent {
        event_id,
        start_sample,
        end_sample,
        channel,
        event_type: QltyEventType::Glitch,
        severity: QltySeverity::Warning,
        origin: QltyOrigin::Recorder,
        comment: "检测到瞬态毛刺".to_string(),
    }
}

fn sample_qlty(events: Vec<QltyEvent>) -> QltyChunkSpec {
    QltyChunkSpec {
        version: 1,
        declared_chunk_bytes: 128,
        declared_file_size: 4096,
        actual_file_size: 4096,
        time_reference: 48_000,
        events,
        summaries: vec![
            QltyChannelSummary {
                channel: 0,
                event_count: 1,
                max_severity: Some(QltySeverity::Warning),
                total_affected_samples: 100,
            },
            QltyChannelSummary {
                channel: 1,
                event_count: 0,
                max_severity: None,
                total_affected_samples: 0,
            },
        ],
    }
}

fn sample_axml() -> AxmlChunkSpec {
    let payload = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ebuCoreMain><coreMetadata><title>母带</title></coreMetadata></ebuCoreMain>".to_string();
    let padded = aligned_riff_chunk_size(payload.len() as u64);
    AxmlChunkSpec {
        format: AxmlFormat::EbuCore,
        declared_chunk_bytes: padded,
        payload,
        root_element: "ebuCoreMain".to_string(),
    }
}

#[test]
fn valid_bwf_meta_passes_and_aggregates() {
    let policy = BwfMetaPolicy::default_strict();
    let spec = BwfMetaSpec {
        sample_rate: 48_000,
        channel_count: 2,
        total_frames: 96_000,
        riff_total_bytes: 1_048_576,
        qlty: Some(sample_qlty(vec![
            sample_event(1, 100, 200, Some(0)),
            sample_event(2, 500, 650, None),
        ])),
        axml: Some(sample_axml()),
    };

    let report = validate_bwf_meta(&spec, &policy).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert!(!r.is_rf64_required);
        assert!(r.warnings.is_empty());
        let q = r.qlty_summary;
        assert!(q.is_some());
        if let Some(qs) = q {
            assert_eq!(qs.event_count, 2);
            assert_eq!(qs.total_affected_samples, 250);
            assert_eq!(qs.earliest_abs_sample, Some(48_100));
            assert_eq!(qs.latest_abs_sample, Some(48_650));
            assert_eq!(qs.affected_channels.len(), 2);
        }
        let a = r.axml_summary;
        assert!(a.is_some());
        if let Some(ax) = a {
            assert_eq!(ax.detected_root, "ebuCoreMain");
            assert_eq!(ax.element_count, 3);
        }
    }
}

#[test]
fn qlty_rejects_inverted_zero_and_out_of_range_timestamps() {
    let policy = BwfMetaPolicy::default_strict();
    let inverted = sample_qlty(vec![sample_event(1, 500, 400, Some(0))]);
    assert_eq!(
        validate_qlty_chunk(&inverted, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::EventTimestampInverted {
            event_id: 1,
            start_sample: 500,
            end_sample: 400,
        })
    );

    let zero_dur = sample_qlty(vec![sample_event(2, 500, 500, Some(0))]);
    assert_eq!(
        validate_qlty_chunk(&zero_dur, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::EventDurationZero { event_id: 2 })
    );

    let oob = sample_qlty(vec![sample_event(3, 900, 1001, Some(0))]);
    assert_eq!(
        validate_qlty_chunk(&oob, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::EventTimestampOutOfRange {
            event_id: 3,
            start_sample: 900,
            end_sample: 1001,
            total_frames: 1000,
        })
    );
}

#[test]
fn qlty_rejects_non_monotonic_duplicate_and_bad_channel() {
    let policy = BwfMetaPolicy::default_strict();
    let non_mono = sample_qlty(vec![
        sample_event(1, 500, 600, Some(0)),
        sample_event(2, 400, 450, Some(0)),
    ]);
    assert_eq!(
        validate_qlty_chunk(&non_mono, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::EventsNotMonotonic {
            prev_event_id: 1,
            prev_start: 500,
            current_event_id: 2,
            current_start: 400,
        })
    );

    let dup = sample_qlty(vec![
        sample_event(7, 100, 200, Some(0)),
        sample_event(7, 300, 400, Some(0)),
    ]);
    assert_eq!(
        validate_qlty_chunk(&dup, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::DuplicateEventId { event_id: 7 })
    );

    let bad_ch = sample_qlty(vec![sample_event(9, 100, 200, Some(2))]);
    assert_eq!(
        validate_qlty_chunk(&bad_ch, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::InvalidEventChannel {
            event_id: 9,
            channel: 2,
            channel_count: 2,
        })
    );
}

#[test]
fn qlty_rejects_unaligned_and_file_size_mismatch() {
    let policy = BwfMetaPolicy::default_strict();
    let mut unaligned = sample_qlty(vec![]);
    unaligned.declared_chunk_bytes = 127;
    assert_eq!(
        validate_qlty_chunk(&unaligned, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::UnalignedChunkSize {
            chunk: BwfChunkKind::Qlty,
            size: 127,
        })
    );

    let mut mismatch = sample_qlty(vec![]);
    mismatch.declared_file_size = 4096;
    mismatch.actual_file_size = 8192;
    assert_eq!(
        validate_qlty_chunk(&mismatch, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::EventFileSizeMismatch {
            declared_size: 4096,
            actual_size: 8192,
        })
    );
}

#[test]
fn qlty_rejects_time_reference_overflow_and_missing_summary() {
    let mut policy = BwfMetaPolicy::default_strict();
    policy.require_full_channel_summary = true;

    let mut overflow = sample_qlty(vec![sample_event(1, 10, 20, Some(0))]);
    overflow.time_reference = u64::MAX - 5;
    assert_eq!(
        validate_qlty_chunk(&overflow, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::TimeReferenceOverflow {
            sample_offset: 10,
            time_reference: u64::MAX - 5,
        })
    );

    let mut missing = sample_qlty(vec![]);
    missing.summaries.pop();
    assert_eq!(
        validate_qlty_chunk(&missing, 48_000, 2, 1000, &policy),
        Err(BwfMetaError::SummaryMissingChannel { channel: 1 })
    );
}

#[test]
fn axml_rejects_empty_mismatch_and_malformed_xml() {
    let policy = BwfMetaPolicy::default_strict();
    let empty = AxmlChunkSpec {
        format: AxmlFormat::Adm,
        declared_chunk_bytes: 0,
        payload: "   ".to_string(),
        root_element: "ebuCoreMain".to_string(),
    };
    assert_eq!(
        validate_axml_chunk(&empty, &policy),
        Err(BwfMetaError::AxmlPayloadEmpty)
    );

    let mut wrong_root = sample_axml();
    wrong_root.root_element = "IXML".to_string();
    assert_eq!(
        validate_axml_chunk(&wrong_root, &policy),
        Err(BwfMetaError::AxmlRootMismatch {
            expected: "IXML".to_string(),
            actual: "ebuCoreMain".to_string(),
        })
    );

    let broken = AxmlChunkSpec {
        format: AxmlFormat::IXml,
        declared_chunk_bytes: 14,
        payload: "<IXML><BWFXML>".to_string(),
        root_element: "IXML".to_string(),
    };
    let err = validate_axml_chunk(&broken, &policy);
    assert!(matches!(err, Err(BwfMetaError::AxmlInvalidXml { .. })));
}

#[test]
fn metadata_budget_and_rf64_threshold_checked() {
    let mut policy = BwfMetaPolicy::default_strict();
    policy.max_total_metadata_bytes = 200;
    let spec = BwfMetaSpec {
        sample_rate: 48_000,
        channel_count: 2,
        total_frames: 96_000,
        riff_total_bytes: 0xFFFF_FFFF + 1,
        qlty: Some(sample_qlty(vec![])),
        axml: Some(sample_axml()),
    };
    assert!(matches!(
        validate_bwf_meta(&spec, &policy),
        Err(BwfMetaError::TotalMetadataBudgetExceeded { .. })
    ));

    let generous = BwfMetaPolicy::default_strict();
    let report = validate_bwf_meta(&spec, &generous).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert!(r.is_rf64_required);
        assert_eq!(r.warnings.len(), 1);
    }
    assert!(requires_rf64(0xFFFF_FFFF + 1));
    assert!(!requires_rf64(0xFFFF_FFFF));
    assert_eq!(sample_to_milliseconds(48_000, 48_000), Ok(1000));
    assert_eq!(
        sample_to_milliseconds(100, 0),
        Err(BwfMetaError::InvalidSampleRate { value: 0 })
    );
}
