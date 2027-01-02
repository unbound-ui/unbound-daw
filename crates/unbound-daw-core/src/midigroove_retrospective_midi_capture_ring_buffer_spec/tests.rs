use super::*;

fn make_event(
    timestamp_ms: u64,
    channel: u8,
    port_id: u8,
    transport_state: CaptureTransportState,
    kind: RawMidiEventKind,
) -> IncomingMidiEvent {
    IncomingMidiEvent {
        timestamp_ms,
        sample_frame: timestamp_ms.saturating_mul(48),
        channel,
        port_id,
        transport_state,
        kind,
    }
}

fn default_tempo_120() -> Result<TempoMap, CaptureError> {
    TempoMap::constant(960, 48_000, 120_000, TimeSignature::common_time())
}

#[test]
fn test_config_presets_and_validation() -> Result<(), CaptureError> {
    let studio = CaptureConfig::default_studio();
    let live = CaptureConfig::live_jam_extended();
    let mobile = CaptureConfig::low_memory_mobile();
    studio.validate()?;
    live.validate()?;
    mobile.validate()?;
    assert!(live.capacity > studio.capacity);
    assert!(mobile.capacity < studio.capacity);

    let mut bad_cap = studio.clone();
    bad_cap.capacity = 2;
    let err = bad_cap.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("环形缓冲区容量无效"));
    }

    let mut bad_ppq = studio.clone();
    bad_ppq.ppq = 0;
    assert!(bad_ppq.validate().is_err());

    let mut bad_sr = studio.clone();
    bad_sr.sample_rate = 4_000;
    assert!(bad_sr.validate().is_err());

    let mut bad_ch = studio.clone();
    bad_ch.allowed_channels.insert(16);
    assert!(bad_ch.validate().is_err());

    let mut bad_gap = studio.clone();
    bad_gap.silence_gap_ms = 20;
    assert!(bad_gap.validate().is_err());

    let mut bad_phrase = studio;
    bad_phrase.max_phrase_duration_ms = 500;
    assert!(bad_phrase.validate().is_err());
    Ok(())
}

#[test]
fn test_tempo_map_conversions_and_bbt() -> Result<(), CaptureError> {
    let map = default_tempo_120()?;
    assert_eq!(map.ms_to_tick(0)?, 0);
    assert_eq!(map.ms_to_tick(500)?, 960);
    assert_eq!(map.ms_to_tick(2_000)?, 3_840);
    assert_eq!(map.tick_to_ms(960)?, 500);
    assert_eq!(map.tick_to_ms(3_840)?, 2_000);
    assert_eq!(map.ms_to_sample_frame(1_000)?, 48_000);
    assert_eq!(map.sample_frame_to_ms(48_000)?, 1_000);

    let bbt0 = map.tick_to_bbt(0)?;
    assert_eq!(bbt0.to_string(), "1.1.000");
    let bbt_bar2 = map.tick_to_bbt(3_840)?;
    assert_eq!(bbt_bar2.to_string(), "2.1.000");
    let bbt_mid = map.tick_to_bbt(4_800 + 240)?;
    assert_eq!(bbt_mid.to_string(), "2.2.240");

    let segs = vec![
        TempoSegment {
            start_tick: 0,
            start_ms: 0,
            bpm_milli: 120_000,
            time_signature: TimeSignature::common_time(),
        },
        TempoSegment {
            start_tick: 3_840,
            start_ms: 0,
            bpm_milli: 60_000,
            time_signature: TimeSignature {
                numerator: 3,
                denominator: 4,
            },
        },
    ];
    let multi = TempoMap::from_segments(960, 48_000, segs)?;
    assert_eq!(multi.segments[1].start_ms, 2_000);
    assert_eq!(multi.tick_to_ms(3_840 + 960)?, 3_000);
    assert_eq!(multi.ms_to_tick(3_000)?, 3_840 + 960);

    let bbt_waltz = multi.tick_to_bbt(3_840 + 2_880)?;
    assert_eq!(bbt_waltz.bar, 3);
    assert_eq!(bbt_waltz.beat, 1);

    let bad_sig = TimeSignature {
        numerator: 4,
        denominator: 3,
    };
    assert!(bad_sig.validate().is_err());
    Ok(())
}

#[test]
fn test_ring_buffer_push_filter_and_monotonic_guard() -> Result<(), CaptureError> {
    let mut cfg = CaptureConfig::default_studio();
    cfg.allowed_channels.insert(0);
    cfg.allowed_channels.insert(1);
    let mut buf = RetrospectiveRingBuffer::new(cfg, default_tempo_120()?)?;

    let s1 = buf.push_event(make_event(
        100,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 100,
        },
    ))?;
    assert_eq!(s1, Some(1));

    let filtered_ch = buf.push_event(make_event(
        120,
        5,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 64,
            velocity: 90,
        },
    ))?;
    assert_eq!(filtered_ch, None);

    let filtered_rec = buf.push_event(make_event(
        140,
        0,
        0,
        CaptureTransportState::RecordingArmedSkipped,
        RawMidiEventKind::NoteOn {
            note: 67,
            velocity: 90,
        },
    ))?;
    assert_eq!(filtered_rec, None);

    let filtered_clk = buf.push_event(make_event(
        150,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ClockPulse,
    ))?;
    assert_eq!(filtered_clk, None);

    let s2 = buf.push_event(make_event(
        200,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 0,
        },
    ))?;
    assert_eq!(s2, Some(2));
    assert_eq!(buf.stats().total_normalized_note_off, 1);
    assert_eq!(buf.stats().total_filtered_out, 3);

    let back_ts = buf.push_event(make_event(
        180,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 62,
            velocity: 80,
        },
    ));
    assert!(matches!(
        back_ts,
        Err(CaptureError::NonMonotonicTimestamp { .. })
    ));

    let mut bad_frame = make_event(
        250,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 62,
            velocity: 80,
        },
    );
    bad_frame.sample_frame = 100;
    let back_fr = buf.push_event(bad_frame);
    assert!(matches!(
        back_fr,
        Err(CaptureError::NonMonotonicSampleFrame { .. })
    ));
    Ok(())
}

#[test]
fn test_orphan_note_off_and_diagnostic_report() -> Result<(), CaptureError> {
    let mut buf =
        RetrospectiveRingBuffer::new(CaptureConfig::default_studio(), default_tempo_120()?)?;
    buf.push_event(make_event(
        50,
        0,
        0,
        CaptureTransportState::Stopped,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 0,
        },
    ))?;
    assert_eq!(buf.stats().total_orphan_note_off, 1);
    let report = buf.diagnostic_report();
    assert_eq!(report.warning_count, 1);
    assert!(report.format_summary_zh().contains("孤立 NoteOff"));
    assert!(report.format_summary_zh().contains("回溯捕获诊断报告"));
    Ok(())
}

#[test]
fn test_overflow_policy_evict_oldest_event_and_drop_incoming() -> Result<(), CaptureError> {
    let mut cfg_evict = CaptureConfig::default_studio();
    cfg_evict.capacity = 4;
    cfg_evict.overflow_policy = OverflowPolicy::EvictOldestEvent;
    let mut buf_evict = RetrospectiveRingBuffer::new(cfg_evict, default_tempo_120()?)?;
    for i in 0..7u64 {
        buf_evict.push_event(make_event(
            i * 100,
            0,
            0,
            CaptureTransportState::Playing,
            RawMidiEventKind::NoteOn {
                note: 60 + (i as u8),
                velocity: 100,
            },
        ))?;
    }
    assert_eq!(buf_evict.len(), 4);
    assert_eq!(buf_evict.stats().total_evicted_events, 3);
    assert_eq!(buf_evict.events().front().map(|e| e.sequence_id), Some(4));

    let mut cfg_drop = CaptureConfig::default_studio();
    cfg_drop.capacity = 4;
    cfg_drop.overflow_policy = OverflowPolicy::DropIncoming;
    let mut buf_drop = RetrospectiveRingBuffer::new(cfg_drop, default_tempo_120()?)?;
    for i in 0..6u64 {
        buf_drop.push_event(make_event(
            i * 100,
            0,
            0,
            CaptureTransportState::Playing,
            RawMidiEventKind::NoteOn {
                note: 60 + (i as u8),
                velocity: 100,
            },
        ))?;
    }
    assert_eq!(buf_drop.len(), 4);
    assert_eq!(buf_drop.stats().total_dropped_overflow, 2);
    assert_eq!(buf_drop.events().back().map(|e| e.sequence_id), Some(4));
    Ok(())
}

#[test]
fn test_overflow_policy_evict_oldest_phrase_and_cc_compaction() -> Result<(), CaptureError> {
    let mut cfg = CaptureConfig::default_studio();
    cfg.capacity = 6;
    cfg.silence_gap_ms = 500;
    cfg.overflow_policy = OverflowPolicy::EvictOldestPhrase;
    let mut buf = RetrospectiveRingBuffer::new(cfg, default_tempo_120()?)?;
    buf.push_event(make_event(
        0,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 90,
        },
    ))?;
    buf.push_event(make_event(
        100,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        1_000,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 64,
            velocity: 95,
        },
    ))?;
    buf.push_event(make_event(
        1_100,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 64,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        2_000,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 67,
            velocity: 100,
        },
    ))?;
    buf.push_event(make_event(
        2_100,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 67,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        3_000,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 72,
            velocity: 110,
        },
    ))?;
    assert_eq!(buf.stats().total_evicted_phrases, 1);
    assert_eq!(buf.events().front().map(|e| e.timestamp_ms), Some(1_000));

    let mut cfg_cc = CaptureConfig::default_studio();
    cfg_cc.capacity = 100;
    cfg_cc.cc_compaction_step = 3;
    cfg_cc.cc_min_interval_ms = 20;
    let mut buf_cc = RetrospectiveRingBuffer::new(cfg_cc, default_tempo_120()?)?;
    for i in 0..10u64 {
        let val = 50u8.saturating_add((i % 2) as u8);
        buf_cc.push_event(make_event(
            i * 5,
            0,
            0,
            CaptureTransportState::Playing,
            RawMidiEventKind::ControlChange {
                controller: 1,
                value: val,
            },
        ))?;
    }
    let removed = buf_cc.compact_cc_stream();
    assert!(removed > 0);
    assert!(buf_cc.len() < 10);
    Ok(())
}

#[test]
fn test_phrase_segmentation_multiple_reasons() -> Result<(), CaptureError> {
    let mut cfg = CaptureConfig::default_studio();
    cfg.silence_gap_ms = 1_000;
    cfg.max_phrase_duration_ms = 3_000;
    let mut buf = RetrospectiveRingBuffer::new(cfg.clone(), default_tempo_120()?)?;
    buf.push_event(make_event(
        0,
        0,
        0,
        CaptureTransportState::Stopped,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 90,
        },
    ))?;
    buf.push_event(make_event(
        200,
        0,
        0,
        CaptureTransportState::Stopped,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        400,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 64,
            velocity: 100,
        },
    ))?;
    buf.push_event(make_event(
        600,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 64,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        2_500,
        1,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 67,
            velocity: 110,
        },
    ))?;
    buf.push_event(make_event(
        2_700,
        1,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 67,
            velocity: 0,
        },
    ))?;

    let seg_cfg = PhraseSegmentationConfig::from_capture_config(&cfg);
    let phrases = buf.segment_phrases(&seg_cfg);
    assert_eq!(phrases.len(), 3);
    assert_eq!(
        phrases[0].boundary_reason,
        PhraseBoundaryReason::BufferStart
    );
    assert_eq!(
        phrases[1].boundary_reason,
        PhraseBoundaryReason::TransportTransition
    );
    assert_eq!(phrases[2].boundary_reason, PhraseBoundaryReason::SilenceGap);
    assert_eq!(phrases[2].dominant_channel, 1);
    assert_eq!(phrases[2].min_pitch, Some(67));
    assert_eq!(phrases[2].max_pitch, Some(67));
    Ok(())
}

#[test]
fn test_sustain_pedal_extension_and_dangling_close() -> Result<(), CaptureError> {
    let mut buf =
        RetrospectiveRingBuffer::new(CaptureConfig::default_studio(), default_tempo_120()?)?;
    buf.push_event(make_event(
        0,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ControlChange {
            controller: 64,
            value: 127,
        },
    ))?;
    buf.push_event(make_event(
        100,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 100,
        },
    ))?;
    buf.push_event(make_event(
        300,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        900,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ControlChange {
            controller: 64,
            value: 0,
        },
    ))?;
    buf.push_event(make_event(
        1_000,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 67,
            velocity: 95,
        },
    ))?;
    buf.push_event(make_event(
        1_500,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ControlChange {
            controller: 1,
            value: 80,
        },
    ))?;

    let take = buf.retrieve(&RetrievalRequest::all_buffered())?;
    assert_eq!(take.notes.len(), 2);
    assert_eq!(take.sustain_extended_count, 1);
    assert_eq!(take.dangling_closed_count, 1);
    assert_eq!(take.notes[0].pitch, 60);
    assert!(take.notes[0].is_sustain_extended);
    assert_eq!(take.notes[0].duration_ms, 800);
    assert_eq!(take.notes[1].pitch, 67);
    assert!(take.notes[1].was_dangling_closed);
    assert_eq!(take.notes[1].duration_ms, 500);
    assert!(!take.automation.is_empty());
    Ok(())
}

#[test]
fn test_retrieval_modes_and_errors() -> Result<(), CaptureError> {
    let mut cfg = CaptureConfig::default_studio();
    cfg.silence_gap_ms = 1_000;
    let mut buf = RetrospectiveRingBuffer::new(cfg, default_tempo_120()?)?;
    assert!(matches!(
        buf.retrieve(&RetrievalRequest::all_buffered()),
        Err(CaptureError::EmptyBuffer)
    ));

    buf.push_event(make_event(
        0,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 48,
            velocity: 80,
        },
    ))?;
    buf.push_event(make_event(
        400,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 48,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        2_000,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 100,
        },
    ))?;
    buf.push_event(make_event(
        2_400,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        2_500,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 64,
            velocity: 105,
        },
    ))?;
    buf.push_event(make_event(
        2_900,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 64,
            velocity: 0,
        },
    ))?;

    let last = buf.retrieve(&RetrievalRequest::last_phrase())?;
    assert_eq!(last.notes.len(), 2);
    assert_eq!(last.notes[0].pitch, 60);

    let mut req_win = RetrievalRequest::all_buffered();
    req_win.mode = RetrievalMode::TimeWindow {
        start_ms: 1_900,
        end_ms: 2_450,
    };
    let win_take = buf.retrieve(&req_win)?;
    assert_eq!(win_take.notes.len(), 1);
    assert_eq!(win_take.notes[0].pitch, 60);

    let mut bad_win = RetrievalRequest::all_buffered();
    bad_win.mode = RetrievalMode::TimeWindow {
        start_ms: 3_000,
        end_ms: 1_000,
    };
    assert!(matches!(
        buf.retrieve(&bad_win),
        Err(CaptureError::InvalidRetrievalWindow { .. })
    ));

    let mut bad_bars = RetrievalRequest::last_bars(0);
    assert!(matches!(
        buf.retrieve(&bad_bars),
        Err(CaptureError::InvalidBarCount { bars: 0 })
    ));
    bad_bars.mode = RetrievalMode::PhraseIndex(99);
    assert!(matches!(
        buf.retrieve(&bad_bars),
        Err(CaptureError::InvalidPhraseIndex { .. })
    ));
    Ok(())
}

#[test]
fn test_beat_alignment_and_tempo_estimation() -> Result<(), CaptureError> {
    let tempo_map = default_tempo_120()?;
    let mut buf = RetrospectiveRingBuffer::new(CaptureConfig::default_studio(), tempo_map.clone())?;
    let onsets = [130u64, 625, 1_135, 1_620, 2_130];
    for (idx, &ts) in onsets.iter().enumerate() {
        let vel = if idx == 2 { 120 } else { 90 };
        buf.push_event(make_event(
            ts,
            0,
            0,
            CaptureTransportState::Stopped,
            RawMidiEventKind::NoteOn {
                note: 60 + (idx as u8) * 2,
                velocity: vel,
            },
        ))?;
        buf.push_event(make_event(
            ts + 180,
            0,
            0,
            CaptureTransportState::Stopped,
            RawMidiEventKind::NoteOff {
                note: 60 + (idx as u8) * 2,
                velocity: 0,
            },
        ))?;
    }
    let take = buf.retrieve(&RetrievalRequest::all_buffered())?;
    let est = estimate_tempo_from_notes(&take.notes, 60_000, 180_000)?;
    assert!(est.is_some());
    if let Some(t) = est {
        assert!(t.bpm_milli >= 117_000 && t.bpm_milli <= 123_000);
        assert!(t.confidence_permille >= 500);
    }

    let mut align_cfg = BeatAlignmentConfig::downbeat_snap(Some(QuantizeGrid::Sixteenth));
    align_cfg.strength_permille = 1_000;
    let aligned = align_take_to_beat(&take, &tempo_map, &align_cfg)?;
    assert_eq!(aligned.aligned_take.notes[0].start_tick, 0);
    assert!(aligned.post_rms_error_ticks <= aligned.pre_rms_error_ticks);

    let mut free_cfg = BeatAlignmentConfig::downbeat_snap(Some(QuantizeGrid::Quarter));
    free_cfg.mode = BeatAlignmentMode::EstimateFreeTempoAndAlign;
    free_cfg.strength_permille = 1_000;
    let free_aligned = align_take_to_beat(&take, &tempo_map, &free_cfg)?;
    assert!(free_aligned.estimated_tempo.is_some());

    let mut accent_cfg = BeatAlignmentConfig::downbeat_snap(None);
    accent_cfg.mode = BeatAlignmentMode::AlignPeakAccentToDownbeat;
    let accent_res = align_take_to_beat(&take, &tempo_map, &accent_cfg)?;
    assert!(accent_res.anchor_shift_ticks < 0);
    Ok(())
}

#[test]
fn test_merge_overlapping_takes_dedup() -> Result<(), CaptureError> {
    let mut buf =
        RetrospectiveRingBuffer::new(CaptureConfig::default_studio(), default_tempo_120()?)?;
    buf.push_event(make_event(
        0,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 85,
        },
    ))?;
    buf.push_event(make_event(
        250,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        500,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 64,
            velocity: 100,
        },
    ))?;
    buf.push_event(make_event(
        750,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 64,
            velocity: 0,
        },
    ))?;
    buf.push_event(make_event(
        1_000,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 67,
            velocity: 95,
        },
    ))?;
    buf.push_event(make_event(
        1_250,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 67,
            velocity: 0,
        },
    ))?;

    let mut r1 = RetrievalRequest::all_buffered();
    r1.mode = RetrievalMode::TimeWindow {
        start_ms: 0,
        end_ms: 800,
    };
    let mut r2 = RetrievalRequest::all_buffered();
    r2.mode = RetrievalMode::TimeWindow {
        start_ms: 450,
        end_ms: 1_300,
    };
    let t1 = buf.retrieve(&r1)?;
    let t2 = buf.retrieve(&r2)?;
    let merged = merge_overlapping_takes(&t1, &t2, 10);
    assert_eq!(merged.notes.len(), 3);
    assert_eq!(merged.notes[0].pitch, 60);
    assert_eq!(merged.notes[1].pitch, 64);
    assert_eq!(merged.notes[2].pitch, 67);
    Ok(())
}

#[test]
fn test_codec_roundtrip_and_checksum_validation() -> Result<(), CaptureError> {
    let mut buf =
        RetrospectiveRingBuffer::new(CaptureConfig::default_studio(), default_tempo_120()?)?;
    buf.push_event(make_event(
        100,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 100,
        },
    ))?;
    buf.push_event(make_event(
        200,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::PitchBend { value: 2_048 },
    ))?;
    buf.push_event(make_event(
        300,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ControlChange {
            controller: 64,
            value: 127,
        },
    ))?;
    buf.push_event(make_event(
        400,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::NoteOff {
            note: 60,
            velocity: 64,
        },
    ))?;
    buf.push_event(make_event(
        500,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ProgramChange { program: 12 },
    ))?;
    buf.push_event(make_event(
        600,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::ChannelPressure { value: 55 },
    ))?;
    buf.push_event(make_event(
        700,
        0,
        0,
        CaptureTransportState::Playing,
        RawMidiEventKind::PolyAftertouch {
            note: 60,
            value: 42,
        },
    ))?;

    let encoded = buf.encode_text();
    let (decoded_cfg, decoded_map, decoded_events) = decode_spec_text(&encoded)?;
    assert_eq!(decoded_cfg.capacity, buf.config().capacity);
    assert_eq!(decoded_map.ppq, buf.tempo_map().ppq);
    assert_eq!(decoded_events.len(), buf.len());
    assert_eq!(
        decoded_events[0].kind,
        RawMidiEventKind::NoteOn {
            note: 60,
            velocity: 100
        }
    );
    assert_eq!(
        decoded_events[1].kind,
        RawMidiEventKind::PitchBend { value: 2_048 }
    );
    assert_eq!(
        decoded_events[6].kind,
        RawMidiEventKind::PolyAftertouch {
            note: 60,
            value: 42
        }
    );

    let tampered = encoded.replace("100", "101");
    let err = decode_spec_text(&tampered);
    assert!(matches!(err, Err(CaptureError::ChecksumMismatch { .. })));
    Ok(())
}
