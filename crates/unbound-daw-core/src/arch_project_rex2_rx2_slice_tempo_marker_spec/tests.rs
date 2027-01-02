use super::{
    Rex2ChannelLayout, Rex2EnvelopeCurve, Rex2FormatVersion, Rex2Header, Rex2ParseError,
    Rex2ParsedDocument, Rex2SliceOffsetRecord, Rex2TempoMarker, encode_rex2_document,
    parse_rex2_document,
};

fn build_sample_doc() -> Rex2ParsedDocument {
    let header = Rex2Header {
        version: Rex2FormatVersion { major: 2, minor: 1 },
        sample_rate_hz: 48_000,
        channels: Rex2ChannelLayout::Stereo,
        total_frames: 192_000,
        base_bpm_milli: 120_000,
        total_bars: 2,
        global_sensitivity_pct: 80,
        loop_start_frame: 0,
        loop_end_frame: 192_000,
        declared_slice_count: 3,
        declared_marker_count: 3,
    };
    let slices = vec![
        Rex2SliceOffsetRecord {
            slice_id: 1,
            start_frame: 0,
            length_frames: 48_000,
            offset_ticks: 0,
            sensitivity_pct: 90,
            transient_strength_q15: 28_000,
            stretch_ratio_bps: 10_000,
            tail_decay_ms: 120,
            muted: false,
            locked: true,
        },
        Rex2SliceOffsetRecord {
            slice_id: 2,
            start_frame: 48_000,
            length_frames: 48_000,
            offset_ticks: 960,
            sensitivity_pct: 60,
            transient_strength_q15: 19_000,
            stretch_ratio_bps: 11_000,
            tail_decay_ms: 85,
            muted: false,
            locked: false,
        },
        Rex2SliceOffsetRecord {
            slice_id: 3,
            start_frame: 96_000,
            length_frames: 96_000,
            offset_ticks: 1_920,
            sensitivity_pct: 35,
            transient_strength_q15: 8_500,
            stretch_ratio_bps: 9_500,
            tail_decay_ms: 200,
            muted: true,
            locked: false,
        },
    ];
    let tempo_markers = vec![
        Rex2TempoMarker {
            bar_index: 0,
            beat_in_bar: 0,
            frame_offset: 0,
            bpm_milli: 120_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            curve_to_next: Rex2EnvelopeCurve::Linear,
        },
        Rex2TempoMarker {
            bar_index: 1,
            beat_in_bar: 0,
            frame_offset: 96_000,
            bpm_milli: 140_000,
            time_sig_numerator: 3,
            time_sig_denominator: 4,
            curve_to_next: Rex2EnvelopeCurve::Exponential { tension_bps: 5_000 },
        },
        Rex2TempoMarker {
            bar_index: 2,
            beat_in_bar: 0,
            frame_offset: 192_000,
            bpm_milli: 160_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            curve_to_next: Rex2EnvelopeCurve::Step,
        },
    ];
    match Rex2ParsedDocument::from_parts(header, slices, tempo_markers) {
        Ok(doc) => doc,
        Err(err) => {
            assert!(false, "样本 REX2 文档构造失败: {err}");
            loop {}
        }
    }
}

#[test]
fn roundtrip_encode_and_parse_succeeds() {
    let doc = build_sample_doc();
    let encoded = match encode_rex2_document(&doc) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    let decoded = match parse_rex2_document(&encoded) {
        Ok(parsed) => parsed,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };
    assert_eq!(decoded, doc);

    let summary = match decoded.validate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "校验失败: {err}");
            return;
        }
    };
    assert_eq!(summary.slice_count, 3);
    assert_eq!(summary.marker_count, 3);
    assert_eq!(summary.total_duration_ms, 4_000);
    assert_eq!(summary.min_bpm_milli, 120_000);
    assert_eq!(summary.max_bpm_milli, 160_000);
    assert_eq!(summary.distinct_time_signatures.len(), 2);
}

#[test]
fn parse_rejects_empty_and_invalid_magic_and_truncated() {
    assert_eq!(parse_rex2_document(&[]), Err(Rex2ParseError::EmptyInput));
    assert!(matches!(
        parse_rex2_document(&[1, 2, 3, 4]),
        Err(Rex2ParseError::TruncatedHeader { .. })
    ));
    let mut bad = vec![0u8; 56];
    bad[0..4].copy_from_slice(b"WAVX");
    assert!(matches!(
        parse_rex2_document(&bad),
        Err(Rex2ParseError::InvalidMagic { .. })
    ));
}

#[test]
fn parse_rejects_trailing_corrupted_data_and_unknown_chunk() {
    let doc = build_sample_doc();
    let mut encoded = match encode_rex2_document(&doc) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    let mut trailing = encoded.clone();
    trailing.extend_from_slice(&[0xAA, 0xBB, 0xCC]);
    assert!(matches!(
        parse_rex2_document(&trailing),
        Err(Rex2ParseError::TrailingCorruptedData { remaining_bytes: 3 })
    ));

    encoded.extend_from_slice(b"JUNK");
    encoded.extend_from_slice(&0u32.to_be_bytes());
    assert!(matches!(
        parse_rex2_document(&encoded),
        Err(Rex2ParseError::UnknownChunkTag { .. })
    ));
}

#[test]
fn validate_rejects_slice_errors() {
    let base = build_sample_doc();

    let mut dup_id = base.clone();
    dup_id.slices[1].slice_id = 1;
    assert!(matches!(
        dup_id.validate(),
        Err(Rex2ParseError::DuplicateSliceId { slice_id: 1 })
    ));

    let mut non_mono = base.clone();
    non_mono.slices[1].start_frame = 0;
    assert!(matches!(
        non_mono.validate(),
        Err(Rex2ParseError::NonMonotonicSliceOffset { index: 1, .. })
    ));

    let mut bad_sens = base.clone();
    bad_sens.slices[0].sensitivity_pct = 101;
    assert!(matches!(
        bad_sens.validate(),
        Err(Rex2ParseError::InvalidTransientSensitivity {
            slice_id: 1,
            value: 101
        })
    ));

    let mut bad_stretch = base.clone();
    bad_stretch.slices[0].stretch_ratio_bps = 1_000;
    assert!(matches!(
        bad_stretch.validate(),
        Err(Rex2ParseError::InvalidStretchRatio { slice_id: 1, .. })
    ));

    let mut bad_decay = base.clone();
    bad_decay.slices[2].tail_decay_ms = 90_000;
    assert!(matches!(
        bad_decay.validate(),
        Err(Rex2ParseError::InvalidTailDecayMs { slice_id: 3, .. })
    ));

    let mut zero_len = base;
    zero_len.slices[0].length_frames = 0;
    assert!(matches!(
        zero_len.validate(),
        Err(Rex2ParseError::InvalidSliceLength {
            slice_id: 1,
            length_frames: 0
        })
    ));
}

#[test]
fn validate_rejects_tempo_and_time_signature_errors() {
    let base = build_sample_doc();

    let mut bad_bpm = base.clone();
    bad_bpm.tempo_markers[1].bpm_milli = 10_000;
    assert!(matches!(
        bad_bpm.validate(),
        Err(Rex2ParseError::InvalidTempoBpm { bar_index: 1, .. })
    ));

    let mut bad_sig = base.clone();
    bad_sig.tempo_markers[1].time_sig_denominator = 3;
    assert!(matches!(
        bad_sig.validate(),
        Err(Rex2ParseError::InvalidTimeSignature {
            bar_index: 1,
            numerator: 3,
            denominator: 3
        })
    ));

    let mut dup_bar = base.clone();
    dup_bar.tempo_markers[1].bar_index = 0;
    assert!(matches!(
        dup_bar.validate(),
        Err(Rex2ParseError::DuplicateBarMarker { bar_index: 0 })
    ));

    let mut missing_init = base;
    missing_init.tempo_markers[0].frame_offset = 100;
    assert!(matches!(
        missing_init.validate(),
        Err(Rex2ParseError::MissingInitialTempoMarker)
    ));
}

#[test]
fn resolve_slice_and_tempo_envelope_interpolation() {
    let doc = build_sample_doc();
    let res = match doc.resolve_slice_at_frame(72_000) {
        Some(val) => val,
        None => {
            assert!(false, "应当命中第二个切片");
            return;
        }
    };
    assert_eq!(res.slice_id, 2);
    assert_eq!(res.relative_frame, 24_000);
    assert_eq!(res.progress_bps, 5_000);
    assert_eq!(res.effective_sensitivity_pct, 48);
    assert!(doc.resolve_slice_at_frame(192_000).is_none());

    let sample_mid = match doc.tempo_at_frame(48_000) {
        Some(val) => val,
        None => {
            assert!(false, "应当返回线性插值速度");
            return;
        }
    };
    assert_eq!(sample_mid.bar_index, 0);
    assert_eq!(sample_mid.bpm_milli, 130_000);
    assert_eq!(sample_mid.time_sig_numerator, 4);
    assert_eq!(sample_mid.time_sig_denominator, 4);

    let step_bpm = Rex2EnvelopeCurve::Step.interpolate_bpm(120_000, 150_000, 32_768);
    assert_eq!(step_bpm, 120_000);

    let log_bpm = Rex2EnvelopeCurve::Logarithmic { tension_bps: 8_000 }
        .interpolate_bpm(120_000, 160_000, 32_768);
    assert!(log_bpm > 140_000 && log_bpm < 160_000);

    let exp_bpm = Rex2EnvelopeCurve::Exponential { tension_bps: 8_000 }
        .interpolate_bpm(120_000, 160_000, 32_768);
    assert!(exp_bpm > 120_000 && exp_bpm < 140_000);
}

#[test]
fn sensitivity_threshold_and_stats_and_range_queries() {
    let mut doc = build_sample_doc();
    let stats = doc.sensitivity_stats();
    assert_eq!(stats.min_pct, 35);
    assert_eq!(stats.max_pct, 90);
    assert_eq!(stats.high_sensitivity_count, 1);
    assert_eq!(stats.locked_slice_count, 1);
    assert_eq!(stats.muted_slice_count, 1);

    let active = match doc.apply_global_sensitivity_threshold(70) {
        Ok(set) => set,
        Err(err) => {
            assert!(false, "应用阈值失败: {err}");
            return;
        }
    };
    assert_eq!(active.len(), 1);
    assert!(active.contains(&1));
    assert!(doc.slice_by_id(2).is_some_and(|s| s.muted));
    assert!(doc.slice_by_id(3).is_some_and(|s| s.muted));

    let in_range = doc.slices_in_frame_range(40_000, 100_000);
    assert_eq!(in_range.len(), 3);

    let deltas = doc.compute_slice_offsets_delta();
    assert_eq!(deltas, vec![(1, 0), (2, 48_000), (3, 48_000)]);
}

#[test]
fn tick_recalculation_and_musical_position_conversion() {
    let mut doc = build_sample_doc();
    assert_eq!(
        doc.recalculate_slice_ticks(0),
        Err(Rex2ParseError::InvalidPpq { ppq: 0 })
    );
    assert!(doc.recalculate_slice_ticks(480).is_ok());
    assert_eq!(doc.slices[1].offset_ticks, 960);

    let pos = doc.frame_to_musical_position(48_000, 480);
    assert_eq!(pos, Some((0, 2, 0)));

    let frame = match doc.musical_position_to_frame(0, 2, 0, 480) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "转换帧偏移失败: {err}");
            return;
        }
    };
    assert_eq!(frame, 48_000);

    assert!(matches!(
        doc.musical_position_to_frame(0, 4, 0, 480),
        Err(Rex2ParseError::MusicalPositionOutOfRange { .. })
    ));
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let err = Rex2ParseError::EmptyInput;
    let msg = err.to_string();
    assert!(msg.contains("输入数据为空"));
    let err2 = Rex2ParseError::MissingInitialTempoMarker;
    assert!(err2.to_string().contains("速度与拍号"));
}
