use super::{
    AuV3MidiOutputBuffer, BlockWindow, MidiEventPriority, MidiMessageKind, MidiOutputBlockConfig,
    MidiOutputBlockError, OverflowPolicy, RunningStatusPolicy, TimestampPolicy,
    classify_midi_message,
};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = MidiOutputBlockConfig::default();
    cfg.max_cables = 0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiOutputBlockError::InvalidBufferConfig(_))
    ));

    let mut cfg2 = MidiOutputBlockConfig::default();
    cfg2.max_cables = 17;
    assert!(matches!(
        cfg2.validate(),
        Err(MidiOutputBlockError::InvalidBufferConfig(_))
    ));

    let mut cfg3 = MidiOutputBlockConfig::default();
    cfg3.sample_rate_hz = 0;
    assert!(matches!(
        cfg3.validate(),
        Err(MidiOutputBlockError::InvalidSampleRate { sample_rate_hz: 0 })
    ));

    let err = MidiOutputBlockError::InvalidBlockFrames { frames: 0 };
    assert!(err.to_string().contains("无效的块帧数"));
}

#[test]
fn deterministic_sort_by_offset_cable_priority_sequence() {
    let cfg = MidiOutputBlockConfig::default();
    let mut buf = match AuV3MidiOutputBuffer::new(cfg) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let window = match BlockWindow::new(1000, 256) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "窗口创建失败: {e}");
            return;
        }
    };
    assert!(buf.begin_block(window).is_ok());

    assert!(buf.push_raw(1064, 0, &[0xB0, 7, 100]).is_ok());
    assert!(buf.push_raw(1000, 1, &[0x90, 60, 100]).is_ok());
    assert!(buf.push_raw(1000, 0, &[0xA0, 60, 50]).is_ok());
    assert!(buf.push_raw(1000, 0, &[0x80, 60, 0]).is_ok());
    assert!(buf.push_raw(1000, 0, &[0x90, 64, 90]).is_ok());
    assert!(buf.push_raw(1000, 0, &[0xF8]).is_ok());

    let report = match buf.flush_sorted() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "刷新失败: {e}");
            return;
        }
    };
    assert_eq!(report.events.len(), 6);
    assert_eq!(report.events[0].block_offset_frames, 0);
    assert_eq!(report.events[0].cable, 0);
    assert_eq!(report.events[0].kind, MidiMessageKind::NoteOff);
    assert_eq!(report.events[1].kind, MidiMessageKind::SystemRealTime);
    assert_eq!(report.events[2].kind, MidiMessageKind::NoteOn);
    assert_eq!(report.events[3].kind, MidiMessageKind::PolyAftertouch);
    assert_eq!(report.events[4].cable, 1);
    assert_eq!(report.events[5].block_offset_frames, 64);
    assert_eq!(report.stats.emitted_count, 6);
    assert_eq!(report.active_cables.len(), 2);
}

#[test]
fn timestamp_clamp_reject_and_carry_over_policies() {
    let mut clamp_cfg = MidiOutputBlockConfig::default();
    clamp_cfg.timestamp_policy = TimestampPolicy::ClampToBlock;
    let mut clamp_buf = match AuV3MidiOutputBuffer::new(clamp_cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w) = BlockWindow::new(500, 128) {
        assert!(clamp_buf.begin_block(w).is_ok());
    }
    assert_eq!(clamp_buf.push_raw(450, 0, &[0x90, 60, 80]), Ok(true));
    assert_eq!(clamp_buf.push_raw(700, 0, &[0x80, 60, 0]), Ok(true));
    if let Ok(report) = clamp_buf.flush_sorted() {
        assert_eq!(report.events[0].block_offset_frames, 0);
        assert!(report.events[0].was_clamped);
        assert_eq!(report.events[1].block_offset_frames, 127);
        assert!(report.events[1].was_clamped);
        assert_eq!(report.stats.clamped_count, 2);
    }

    let mut reject_cfg = MidiOutputBlockConfig::default();
    reject_cfg.timestamp_policy = TimestampPolicy::RejectOutOfRange;
    let mut reject_buf = match AuV3MidiOutputBuffer::new(reject_cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w) = BlockWindow::new(500, 128) {
        assert!(reject_buf.begin_block(w).is_ok());
    }
    assert!(matches!(
        reject_buf.push_raw(499, 0, &[0x90, 60, 80]),
        Err(MidiOutputBlockError::TimestampBeforeBlock { .. })
    ));
    assert!(matches!(
        reject_buf.push_raw(628, 0, &[0x80, 60, 0]),
        Err(MidiOutputBlockError::TimestampAfterBlock { .. })
    ));

    let mut carry_cfg = MidiOutputBlockConfig::default();
    carry_cfg.timestamp_policy = TimestampPolicy::CarryLateToNextBlock;
    let mut carry_buf = match AuV3MidiOutputBuffer::new(carry_cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w1) = BlockWindow::new(0, 64) {
        assert!(carry_buf.begin_block(w1).is_ok());
    }
    assert_eq!(carry_buf.push_raw(10, 0, &[0x90, 60, 100]), Ok(true));
    assert_eq!(carry_buf.push_raw(80, 0, &[0x80, 60, 0]), Ok(false));
    assert_eq!(carry_buf.pending_carry_over_len(), 1);
    if let Ok(r1) = carry_buf.flush_sorted() {
        assert_eq!(r1.events.len(), 1);
        assert_eq!(r1.stats.carried_over_count, 1);
    }
    if let Ok(w2) = BlockWindow::new(64, 64) {
        assert_eq!(carry_buf.begin_block(w2), Ok(1));
    }
    assert_eq!(carry_buf.pending_carry_over_len(), 0);
    if let Ok(r2) = carry_buf.flush_sorted() {
        assert_eq!(r2.events.len(), 1);
        assert_eq!(r2.events[0].block_offset_frames, 16);
        assert_eq!(r2.events[0].kind, MidiMessageKind::NoteOff);
    }
}

#[test]
fn overflow_drop_lowest_priority_preserves_note_off() {
    let mut cfg = MidiOutputBlockConfig::default();
    cfg.max_events_per_block = 2;
    cfg.overflow_policy = OverflowPolicy::DropLowestPriority;
    cfg.preserve_note_off_on_overflow = true;

    let mut buf = match AuV3MidiOutputBuffer::new(cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w) = BlockWindow::new(0, 64) {
        assert!(buf.begin_block(w).is_ok());
    }
    assert_eq!(buf.push_raw(0, 0, &[0x80, 60, 0]), Ok(true));
    assert_eq!(buf.push_raw(1, 0, &[0xA0, 60, 40]), Ok(true));
    assert_eq!(buf.push_raw(2, 0, &[0x90, 62, 100]), Ok(true));

    if let Ok(report) = buf.flush_sorted() {
        assert_eq!(report.events.len(), 2);
        assert_eq!(report.events[0].kind, MidiMessageKind::NoteOff);
        assert_eq!(report.events[1].kind, MidiMessageKind::NoteOn);
        assert_eq!(report.stats.dropped_count, 1);
    }
}

#[test]
fn running_status_expansion_and_rejection() {
    let mut reject_cfg = MidiOutputBlockConfig::default();
    reject_cfg.running_status_policy = RunningStatusPolicy::RejectRunningStatus;
    let mut reject_buf = match AuV3MidiOutputBuffer::new(reject_cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w) = BlockWindow::new(0, 64) {
        assert!(reject_buf.begin_block(w).is_ok());
    }
    assert_eq!(reject_buf.push_raw(0, 0, &[0x90, 60, 100]), Ok(true));
    assert!(matches!(
        reject_buf.push_raw(4, 0, &[64, 90]),
        Err(MidiOutputBlockError::MalformedMidiStatus { status: 64 })
    ));

    let mut expand_cfg = MidiOutputBlockConfig::default();
    expand_cfg.running_status_policy = RunningStatusPolicy::ExpandWithLastStatus;
    let mut expand_buf = match AuV3MidiOutputBuffer::new(expand_cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w) = BlockWindow::new(0, 64) {
        assert!(expand_buf.begin_block(w).is_ok());
    }
    assert_eq!(expand_buf.push_raw(0, 0, &[0x90, 60, 100]), Ok(true));
    assert_eq!(expand_buf.push_raw(4, 0, &[64, 90]), Ok(true));
    if let Ok(report) = expand_buf.flush_sorted() {
        assert_eq!(report.events.len(), 2);
        assert!(report.events[1].expanded_running_status);
        assert_eq!(report.events[1].bytes, vec![0x90, 64, 90]);
        assert_eq!(report.stats.running_status_expanded_count, 1);
    }
}

#[test]
fn realtime_deduplication_and_sysex_validation() {
    let mut cfg = MidiOutputBlockConfig::default();
    cfg.deduplicate_identical_realtime = true;
    cfg.max_sysex_bytes = 8;

    let mut buf = match AuV3MidiOutputBuffer::new(cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    if let Ok(w) = BlockWindow::new(0, 64) {
        assert!(buf.begin_block(w).is_ok());
    }
    assert_eq!(buf.push_raw(12, 0, &[0xF8]), Ok(true));
    assert_eq!(buf.push_raw(12, 0, &[0xF8]), Ok(true));
    assert_eq!(buf.push_raw(12, 1, &[0xF8]), Ok(true));
    assert_eq!(buf.push_raw(20, 0, &[0xF0, 0x7E, 0x01, 0xF7]), Ok(true));
    assert!(matches!(
        buf.push_raw(20, 0, &[0xF0, 1, 2, 3, 4, 5, 6, 7, 0xF7]),
        Err(MidiOutputBlockError::SysexLimitExceeded {
            max_bytes: 8,
            actual_bytes: 9
        })
    ));

    if let Ok(report) = buf.flush_sorted() {
        assert_eq!(report.events.len(), 3);
        assert_eq!(report.stats.deduped_realtime_count, 1);
        let fp1 = buf.block_audit_fingerprint(&report);
        let fp2 = buf.block_audit_fingerprint(&report);
        assert_eq!(fp1, fp2);
    }
}

#[test]
fn classify_velocity_zero_note_on_and_all_notes_off() {
    assert_eq!(
        classify_midi_message(&[0x92, 60, 0]),
        Ok((
            MidiMessageKind::NoteOff,
            Some(2),
            MidiEventPriority::Critical
        ))
    );
    assert_eq!(
        classify_midi_message(&[0xB3, 123, 0]),
        Ok((
            MidiMessageKind::ControlChange,
            Some(3),
            MidiEventPriority::Critical
        ))
    );
    assert!(matches!(
        classify_midi_message(&[]),
        Err(MidiOutputBlockError::EmptyMidiPayload)
    ));
    assert!(matches!(
        classify_midi_message(&[0x90, 60]),
        Err(MidiOutputBlockError::InvalidPayloadLength {
            status: 0x90,
            required: 3,
            actual: 2
        })
    ));
}
