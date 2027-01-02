use super::*;

fn default_buffer(capacity: usize) -> RetrospectiveRingBuffer {
    let config = RetrospectiveConfig {
        capacity_events: capacity,
        ..RetrospectiveConfig::default()
    };
    RetrospectiveRingBuffer::new(config)
        .ok()
        .unwrap_or_else(|| loop {})
}

#[test]
fn config_validation_rejects_invalid_values() {
    let zero_cap = RetrospectiveConfig {
        capacity_events: 0,
        ..RetrospectiveConfig::default()
    };
    assert_eq!(
        zero_cap.validate(),
        Err(RetrospectiveError::InvalidCapacity)
    );

    let zero_ppq = RetrospectiveConfig {
        ppq: 0,
        ..RetrospectiveConfig::default()
    };
    assert_eq!(zero_ppq.validate(), Err(RetrospectiveError::InvalidPpq));

    let bad_sig = RetrospectiveConfig {
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 3,
        },
        ..RetrospectiveConfig::default()
    };
    assert_eq!(
        bad_sig.validate(),
        Err(RetrospectiveError::InvalidTimeSignature)
    );

    let zero_bpm = RetrospectiveConfig {
        bpm_milli: 0,
        ..RetrospectiveConfig::default()
    };
    assert_eq!(zero_bpm.validate(), Err(RetrospectiveError::InvalidBpm));
}

#[test]
fn time_signature_bar_ticks() {
    let sig_4_4 = TimeSignature::new(4, 4);
    assert_eq!(sig_4_4.and_then(|s| s.ticks_per_bar(480)), Ok(1920));

    let sig_3_4 = TimeSignature::new(3, 4);
    assert_eq!(sig_3_4.and_then(|s| s.ticks_per_bar(480)), Ok(1440));

    let sig_6_8 = TimeSignature::new(6, 8);
    assert_eq!(sig_6_8.and_then(|s| s.ticks_per_bar(480)), Ok(1440));
}

#[test]
fn ring_buffer_overwrite_oldest_policy() {
    let mut buf = default_buffer(3);
    assert_eq!(
        buf.push_event(
            0,
            0,
            1,
            MidiPayload::NoteOn {
                note: 60,
                velocity: 100
            }
        ),
        Ok(Some(1))
    );
    assert_eq!(
        buf.push_event(
            120,
            0,
            1,
            MidiPayload::NoteOff {
                note: 60,
                velocity: 0
            }
        ),
        Ok(Some(2))
    );
    assert_eq!(
        buf.push_event(
            240,
            1,
            1,
            MidiPayload::NoteOn {
                note: 64,
                velocity: 90
            }
        ),
        Ok(Some(3))
    );
    assert_eq!(
        buf.push_event(
            360,
            1,
            1,
            MidiPayload::NoteOff {
                note: 64,
                velocity: 0
            }
        ),
        Ok(Some(4))
    );
    assert_eq!(buf.len(), 3);
    assert_eq!(buf.dropped_events(), 1);
    assert_eq!(buf.earliest_tick(), Some(120));
    assert_eq!(buf.latest_tick(), Some(360));
    assert_eq!(buf.channel_counts().get(&0), Some(&1));
    assert_eq!(buf.channel_counts().get(&1), Some(&2));
}

#[test]
fn ring_buffer_reject_when_full_policy() {
    let config = RetrospectiveConfig {
        capacity_events: 2,
        overflow_policy: OverflowPolicy::RejectWhenFull,
        ..RetrospectiveConfig::default()
    };
    let mut buf = match RetrospectiveRingBuffer::new(config) {
        Ok(b) => b,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        buf.push_event(
            0,
            0,
            1,
            MidiPayload::NoteOn {
                note: 60,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        buf.push_event(
            100,
            0,
            1,
            MidiPayload::NoteOff {
                note: 60,
                velocity: 0
            }
        )
        .is_ok()
    );
    assert_eq!(
        buf.push_event(
            200,
            0,
            1,
            MidiPayload::NoteOn {
                note: 62,
                velocity: 100
            }
        ),
        Err(RetrospectiveError::CaptureBufferFull { capacity: 2 })
    );
}

#[test]
fn monotonic_and_range_validation() {
    let mut buf = default_buffer(16);
    assert_eq!(
        buf.push_event(0, 16, 1, MidiPayload::SustainPedal { pressed: true }),
        Err(RetrospectiveError::InvalidChannel(16))
    );
    assert_eq!(
        buf.push_event(
            0,
            0,
            1,
            MidiPayload::NoteOn {
                note: 128,
                velocity: 80
            }
        ),
        Err(RetrospectiveError::InvalidDataByte(128))
    );
    assert_eq!(
        buf.push_event(0, 0, 1, MidiPayload::PitchBend { value: 16_384 }),
        Err(RetrospectiveError::InvalidPitchBend(16_384))
    );
    assert!(
        buf.push_event(480, 0, 1, MidiPayload::SustainPedal { pressed: true })
            .is_ok()
    );
    assert_eq!(
        buf.push_event(479, 0, 1, MidiPayload::SustainPedal { pressed: false }),
        Err(RetrospectiveError::NonMonotonicTick {
            previous: 480,
            current: 479,
        })
    );
}

#[test]
fn same_tick_dedup_behavior() {
    let config = RetrospectiveConfig {
        capacity_events: 16,
        dedup_same_tick_identical: true,
        ..RetrospectiveConfig::default()
    };
    let mut buf = match RetrospectiveRingBuffer::new(config) {
        Ok(b) => b,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let payload = MidiPayload::ControlChange {
        controller: 7,
        value: 100,
    };
    assert_eq!(buf.push_event(240, 0, 1, payload), Ok(Some(1)));
    assert_eq!(buf.push_event(240, 0, 1, payload), Ok(None));
    assert_eq!(buf.push_event(480, 0, 1, payload), Ok(Some(2)));
    assert_eq!(buf.len(), 2);
}

#[test]
fn bar_alignment_modes() {
    let sig = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let floor_win = align_window_to_bars(500, 2100, 480, sig, BarAlignmentMode::SnapFloorToBar);
    assert_eq!(
        floor_win.map(|w| (w.aligned_start_tick, w.aligned_end_tick, w.bar_count)),
        Ok((0, 3840, 2))
    );

    let near_win = align_window_to_bars(1000, 2800, 480, sig, BarAlignmentMode::SnapNearestBar);
    assert_eq!(
        near_win.map(|w| (w.aligned_start_tick, w.aligned_end_tick, w.bar_count)),
        Ok((1920, 3840, 1))
    );

    let ceil_win = align_window_to_bars(100, 2000, 480, sig, BarAlignmentMode::SnapCeilToBar);
    assert_eq!(
        ceil_win.map(|w| (w.aligned_start_tick, w.aligned_end_tick, w.bar_count)),
        Ok((1920, 3840, 1))
    );

    let rel_win = align_window_to_bars(300, 2220, 480, sig, BarAlignmentMode::RelativeToFirstEvent);
    assert_eq!(
        rel_win.map(|w| (w.aligned_start_tick, w.aligned_end_tick, w.bar_count)),
        Ok((300, 2220, 1))
    );
}

#[test]
fn extract_pairs_notes_closes_hanging_and_rebases() {
    let mut buf = default_buffer(64);
    assert!(
        buf.push_event(
            2000,
            0,
            1,
            MidiPayload::NoteOn {
                note: 60,
                velocity: 110
            }
        )
        .is_ok()
    );
    assert!(
        buf.push_event(
            2480,
            0,
            1,
            MidiPayload::NoteOn {
                note: 60,
                velocity: 0
            }
        )
        .is_ok()
    );
    assert!(
        buf.push_event(2600, 0, 1, MidiPayload::SustainPedal { pressed: true })
            .is_ok()
    );
    assert!(
        buf.push_event(
            2960,
            0,
            1,
            MidiPayload::NoteOn {
                note: 67,
                velocity: 95
            }
        )
        .is_ok()
    );

    let request = ExtractionRequest {
        alignment: BarAlignmentMode::SnapFloorToBar,
        rebase_to_zero: true,
        ..ExtractionRequest::default()
    };
    let report = match buf.extract(&request) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.window.aligned_start_tick, 1920);
    assert_eq!(report.window.aligned_end_tick, 3840);
    assert_eq!(report.window.bar_count, 1);
    assert_eq!(report.sustain_events, 1);
    assert_eq!(report.hanging_notes_closed, 1);
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.notes[0].note, 60);
    assert_eq!(report.notes[0].start_tick, 80);
    assert_eq!(report.notes[0].end_tick, 560);
    assert!(!report.notes[0].closed_synthetically);
    assert_eq!(report.notes[1].note, 67);
    assert_eq!(report.notes[1].start_tick, 1040);
    assert_eq!(report.notes[1].end_tick, 1920);
    assert!(report.notes[1].closed_synthetically);
    assert_eq!(report.total_duration_micros, 2_000_000);
}

#[test]
fn extract_filters_by_channel_and_track_and_quantizes() {
    let mut buf = default_buffer(64);
    assert!(
        buf.push_event(
            125,
            0,
            1,
            MidiPayload::NoteOn {
                note: 60,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        buf.push_event(
            130,
            1,
            2,
            MidiPayload::NoteOn {
                note: 72,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        buf.push_event(
            490,
            0,
            1,
            MidiPayload::NoteOff {
                note: 60,
                velocity: 0
            }
        )
        .is_ok()
    );
    assert!(
        buf.push_event(
            500,
            1,
            2,
            MidiPayload::NoteOff {
                note: 72,
                velocity: 0
            }
        )
        .is_ok()
    );

    let mut channels = BTreeSet::new();
    channels.insert(1);
    let mut tracks = BTreeSet::new();
    tracks.insert(2);
    let request = ExtractionRequest {
        quantize_grid_ticks: Some(120),
        channel_filter: Some(channels),
        track_filter: Some(tracks),
        ..ExtractionRequest::default()
    };
    let report = match buf.extract(&request) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.events.len(), 2);
    assert_eq!(report.events[0].tick, 120);
    assert_eq!(report.events[1].tick, 480);
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].note, 72);
    assert_eq!(report.notes[0].start_tick, 120);
    assert_eq!(report.notes[0].end_tick, 480);
}

#[test]
fn prune_before_and_empty_extract() {
    let mut buf = default_buffer(16);
    assert!(
        buf.push_event(100, 0, 1, MidiPayload::SustainPedal { pressed: true })
            .is_ok()
    );
    assert!(
        buf.push_event(500, 0, 1, MidiPayload::SustainPedal { pressed: false })
            .is_ok()
    );
    assert_eq!(buf.prune_before(300), 1);
    assert_eq!(buf.len(), 1);
    assert_eq!(buf.dropped_events(), 1);
    assert_eq!(buf.prune_before(600), 1);
    assert!(buf.is_empty());
    assert_eq!(
        buf.extract(&ExtractionRequest::default()),
        Err(RetrospectiveError::EmptyCapture)
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        RetrospectiveError::InvalidCapacity,
        RetrospectiveError::InvalidPpq,
        RetrospectiveError::InvalidTimeSignature,
        RetrospectiveError::InvalidBpm,
        RetrospectiveError::InvalidChannel(16),
        RetrospectiveError::InvalidDataByte(200),
        RetrospectiveError::InvalidPitchBend(20_000),
        RetrospectiveError::NonMonotonicTick {
            previous: 10,
            current: 5,
        },
        RetrospectiveError::WindowOutOfRange { start: 10, end: 5 },
        RetrospectiveError::EmptyCapture,
        RetrospectiveError::InvalidWindowBars,
        RetrospectiveError::InvalidQuantizeGrid,
        RetrospectiveError::InvalidPrerollTicks,
        RetrospectiveError::CaptureBufferFull { capacity: 4 },
        RetrospectiveError::TrackFilterEmpty,
        RetrospectiveError::ChannelFilterEmpty,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
