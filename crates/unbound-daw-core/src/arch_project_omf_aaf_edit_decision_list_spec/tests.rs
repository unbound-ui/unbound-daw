use super::{
    ConvertedClipEvent, EdlClipEvent, EdlConversionPlan, EdlProjectDocument, EdlSpecError,
    FadeShape, FadeSpec, GainRepresentation, InterchangeFormat, PullMode, SmpteTimecode,
    TimecodeOffsetPolicy, TimecodeRate, TrackKind, convert_edl_document, convert_gain,
    db_to_linear, detect_track_overlaps, effective_gain_db, from_linear_gain, linear_to_db,
    to_linear_gain,
};
use std::collections::BTreeMap;

fn sample_origin(hours: u8, rate: TimecodeRate) -> SmpteTimecode {
    SmpteTimecode {
        hours,
        minutes: 0,
        seconds: 0,
        frames: 0,
        rate,
    }
}

#[test]
fn smpte_drop_frame_roundtrip_and_skip_validation() {
    let invalid = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        rate: TimecodeRate::Fps2997Drop,
    };
    assert!(matches!(
        invalid.validate(),
        Err(EdlSpecError::InvalidTimecode { .. })
    ));

    let valid_10th = SmpteTimecode {
        hours: 0,
        minutes: 10,
        seconds: 0,
        frames: 0,
        rate: TimecodeRate::Fps2997Drop,
    };
    let idx_10th = valid_10th.to_frame_index().ok();
    assert_eq!(idx_10th, Some(17_982));

    let restored = SmpteTimecode::from_frame_index(17_982, TimecodeRate::Fps2997Drop).ok();
    assert_eq!(restored, Some(valid_10th));
    assert_eq!(valid_10th.format_canonical(), "00:10:00;00");
}

#[test]
fn smpte_5994_drop_frame_and_offset() {
    let tc = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 4,
        rate: TimecodeRate::Fps5994Drop,
    };
    let idx = tc.to_frame_index().ok();
    assert_eq!(idx, Some(3_600));
    let back = SmpteTimecode::from_frame_index(3_600, TimecodeRate::Fps5994Drop).ok();
    assert_eq!(back, Some(tc));

    let shifted = tc.offset_by_frames(-10).ok();
    assert_eq!(
        shifted,
        Some(SmpteTimecode {
            hours: 0,
            minutes: 0,
            seconds: 59,
            frames: 50,
            rate: TimecodeRate::Fps5994Drop,
        })
    );
}

#[test]
fn timecode_offset_and_pull_modes() {
    let policy = TimecodeOffsetPolicy {
        source_origin: sample_origin(1, TimecodeRate::Fps24),
        target_origin: sample_origin(0, TimecodeRate::Fps24),
        sample_rate_hz: 48_000,
        pull_mode: PullMode::PullUp01Pct,
        subframe_rounding_samples: 100,
    };
    let source_origin_samples = sample_origin(1, TimecodeRate::Fps24)
        .to_samples(48_000)
        .ok();
    assert_eq!(source_origin_samples, Some(172_800_000));
    let result = policy.convert_timeline_sample(172_800_000 + 48_000).ok();
    assert_eq!(result, Some(48_000));
    let negative = policy.convert_timeline_sample(0).ok();
    assert_eq!(negative, Some(-172_972_800));
}

#[test]
fn gain_representation_conversions() {
    let db = linear_to_db(0.5).ok().unwrap_or(0.0);
    assert!((db - (-6.0205999)).abs() < 0.001);

    let lin = db_to_linear(-6.0205999).ok().unwrap_or(0.0);
    assert!((lin - 0.5).abs() < 0.001);

    let omf = convert_gain(
        0.0,
        GainRepresentation::Decibels,
        GainRepresentation::OmfSignedScale,
    )
    .ok()
    .unwrap_or(0.0);
    assert_eq!(omf, 32_767.0);

    let back_lin = to_linear_gain(GainRepresentation::OmfSignedScale, omf)
        .ok()
        .unwrap_or(0.0);
    assert!((back_lin - 1.0).abs() < 1.0e-9);

    let aaf = from_linear_gain(GainRepresentation::AafRational, 0.25)
        .ok()
        .unwrap_or(0.0);
    assert!((aaf - 0.25).abs() < 1.0e-6);

    let ceiling_err = effective_gain_db(6.0, 4.0, 3.0, 12.0);
    assert!(matches!(
        ceiling_err,
        Err(EdlSpecError::GainExceedsSafetyCeiling { .. })
    ));
}

#[test]
fn fade_curve_evaluation_and_format_mapping() {
    let fade_in = FadeSpec {
        shape: FadeShape::EqualPower,
        duration_samples: 1_000,
        curve_tension: 1.0,
    };
    let mid_in = fade_in.gain_at_sample(500, true).ok().unwrap_or(0.0);
    assert!((mid_in - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-6);

    let mid_out = fade_in.gain_at_sample(500, false).ok().unwrap_or(0.0);
    assert!((mid_out - (1.0 - core::f64::consts::FRAC_1_SQRT_2)).abs() < 1.0e-6);

    let (omf_shape, lossy_omf) = FadeShape::Exponential.map_for_format(InterchangeFormat::Omf);
    assert_eq!(omf_shape, FadeShape::SCurve);
    assert!(lossy_omf);

    let (aaf_shape, lossy_aaf) = FadeShape::Exponential.map_for_format(InterchangeFormat::Aaf);
    assert_eq!(aaf_shape, FadeShape::Exponential);
    assert!(!lossy_aaf);

    let (cmx_shape, lossy_cmx) = FadeShape::SCurve.map_for_format(InterchangeFormat::Cmx3600Edl);
    assert_eq!(cmx_shape, FadeShape::Linear);
    assert!(lossy_cmx);
}

#[test]
fn convert_document_and_detect_overlaps() {
    let mut track_kinds = BTreeMap::new();
    track_kinds.insert(String::from("A1"), TrackKind::Mono);
    track_kinds.insert(String::from("A2"), TrackKind::Stereo);

    let mut metadata = BTreeMap::new();
    metadata.insert(String::from("reel_note"), String::from("主对白"));

    let doc = EdlProjectDocument {
        project_name: String::from("电影混音交换测试"),
        source_format: InterchangeFormat::Aaf,
        sample_rate_hz: 48_000,
        timecode_rate: TimecodeRate::Fps25,
        origin: sample_origin(1, TimecodeRate::Fps25),
        track_kinds,
        events: vec![
            EdlClipEvent {
                event_id: String::from("EV-01"),
                track_id: String::from("A1"),
                source_reel: String::from("BOOM_01"),
                source_in_sample: 0,
                source_out_sample: 96_000,
                record_in_sample: 172_800_000,
                record_out_sample: 172_896_000,
                gain_db: -3.0,
                phase_inverted: false,
                fade_in: Some(FadeSpec {
                    shape: FadeShape::Exponential,
                    duration_samples: 4_800,
                    curve_tension: 1.0,
                }),
                fade_out: None,
                handles_head_samples: 2_400,
                handles_tail_samples: 2_400,
                metadata: metadata.clone(),
            },
            EdlClipEvent {
                event_id: String::from("EV-02"),
                track_id: String::from("A1"),
                source_reel: String::from("LAV_02"),
                source_in_sample: 0,
                source_out_sample: 96_000,
                record_in_sample: 172_848_000,
                record_out_sample: 172_944_000,
                gain_db: 0.0,
                phase_inverted: true,
                fade_in: None,
                fade_out: Some(FadeSpec {
                    shape: FadeShape::EqualPower,
                    duration_samples: 4_800,
                    curve_tension: 0.5,
                }),
                handles_head_samples: 1_200,
                handles_tail_samples: 1_200,
                metadata,
            },
        ],
    };

    let plan = EdlConversionPlan {
        target_format: InterchangeFormat::Omf,
        offset_policy: TimecodeOffsetPolicy {
            source_origin: sample_origin(1, TimecodeRate::Fps25),
            target_origin: sample_origin(0, TimecodeRate::Fps25),
            sample_rate_hz: 48_000,
            pull_mode: PullMode::None,
            subframe_rounding_samples: 1,
        },
        target_gain_repr: GainRepresentation::OmfSignedScale,
        max_safe_gain_db: 12.0,
        clamp_negative_timeline: false,
        preserve_handles: true,
    };

    let report = convert_edl_document(&doc, &plan).ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert_eq!(rep.converted_events.len(), 2);
        assert_eq!(rep.lossy_event_count, 1);
        assert_eq!(rep.touched_tracks.len(), 1);
        assert_eq!(rep.total_timeline_span_samples, 144_000);
        assert_eq!(rep.warnings.len(), 1);

        let ev0 = &rep.converted_events[0];
        assert_eq!(ev0.target_record_in_sample, 0);
        assert_eq!(ev0.target_record_in_tc.format_canonical(), "00:00:00:00");
        assert_eq!(ev0.retained_head_handle_samples, 2_400);
        assert!(ev0.lossy_fade_mapped);

        let overlaps = detect_track_overlaps(&rep.converted_events);
        assert_eq!(
            overlaps.get("A1"),
            Some(&vec![(String::from("EV-01"), String::from("EV-02"))])
        );
    }
}

#[test]
fn convert_document_clamps_negative_when_allowed_and_errors_when_disallowed() {
    let mut track_kinds = BTreeMap::new();
    track_kinds.insert(String::from("A1"), TrackKind::Mono);

    let doc = EdlProjectDocument {
        project_name: String::from("负起点边界测试"),
        source_format: InterchangeFormat::Omf,
        sample_rate_hz: 48_000,
        timecode_rate: TimecodeRate::Fps24,
        origin: sample_origin(1, TimecodeRate::Fps24),
        track_kinds,
        events: vec![EdlClipEvent {
            event_id: String::from("EV-NEG"),
            track_id: String::from("A1"),
            source_reel: String::from("SFX_1"),
            source_in_sample: 0,
            source_out_sample: 96_000,
            record_in_sample: 100_000,
            record_out_sample: 200_000,
            gain_db: 0.0,
            phase_inverted: false,
            fade_in: None,
            fade_out: None,
            handles_head_samples: 0,
            handles_tail_samples: 0,
            metadata: BTreeMap::new(),
        }],
    };

    let strict_plan = EdlConversionPlan {
        target_format: InterchangeFormat::Aaf,
        offset_policy: TimecodeOffsetPolicy {
            source_origin: sample_origin(1, TimecodeRate::Fps24),
            target_origin: sample_origin(0, TimecodeRate::Fps24),
            sample_rate_hz: 48_000,
            pull_mode: PullMode::None,
            subframe_rounding_samples: 1,
        },
        target_gain_repr: GainRepresentation::Linear,
        max_safe_gain_db: 6.0,
        clamp_negative_timeline: false,
        preserve_handles: false,
    };
    let err = convert_edl_document(&doc, &strict_plan);
    assert!(matches!(
        err,
        Err(EdlSpecError::NegativeTimelinePosition { .. })
    ));

    let mut clamp_plan = strict_plan;
    clamp_plan.clamp_negative_timeline = true;
    let clamped = convert_edl_document(&doc, &clamp_plan).ok();
    assert!(clamped.is_some());
    if let Some(rep) = clamped {
        assert_eq!(rep.converted_events[0].target_record_in_sample, 0);
        assert_eq!(rep.converted_events[0].target_record_out_sample, 1);
        assert_eq!(rep.warnings.len(), 1);
    }
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = EdlSpecError::UnknownTrackId {
        event_id: String::from("E1"),
        track_id: String::from("T9"),
    };
    let text = format!("{}", err);
    assert!(text.contains("轨道编号"));

    let empty_overlaps: Vec<ConvertedClipEvent> = Vec::new();
    assert!(detect_track_overlaps(&empty_overlaps).is_empty());
}
