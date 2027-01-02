use super::{
    AudioBlockMidiQueue, MidiEvent, MidiEventSlab, MidiMessageKind, MidiPriority, SlabError,
    SysExReassembler, SysExReassemblyResult, build_audit_report, split_sysex_payload,
};

#[test]
fn slab_alloc_free_and_high_water_mark_zero_realloc() -> Result<(), SlabError> {
    let mut slab = MidiEventSlab::with_capacity(4)?;
    let initial_cap = slab.backing_capacity();
    assert_eq!(slab.capacity(), 4);

    let e1 = MidiEvent::new(
        0,
        0,
        MidiMessageKind::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
    )?;
    let e2 = MidiEvent::new(
        10,
        0,
        MidiMessageKind::NoteOn {
            channel: 1,
            note: 64,
            velocity: 90,
        },
    )?;
    let e3 = MidiEvent::new(
        20,
        0,
        MidiMessageKind::ControlChange {
            channel: 0,
            controller: 7,
            value: 127,
        },
    )?;

    let h1 = slab.alloc(e1)?;
    let h2 = slab.alloc(e2)?;
    let h3 = slab.alloc(e3)?;
    assert_eq!(slab.active_count(), 3);
    assert_eq!(slab.backing_capacity(), initial_cap);
    slab.validate_invariants()?;

    let got = slab.get(h2)?;
    assert_eq!(*got, e2);

    let freed = slab.free(h2)?;
    assert_eq!(freed, e2);
    assert_eq!(slab.stats().high_water_mark, 3);
    assert_eq!(slab.stats().free_slots, 2);

    let h4 = slab.alloc(e2)?;
    assert_eq!(h4.index(), h2.index());
    assert_ne!(h4.epoch(), h2.epoch());

    let _ = slab.free(h1)?;
    let _ = slab.free(h3)?;
    let _ = slab.free(h4)?;
    assert_eq!(slab.active_count(), 0);
    assert_eq!(slab.backing_capacity(), initial_cap);
    slab.validate_invariants()?;
    Ok(())
}

#[test]
fn slab_rejects_stale_handle_double_free_and_exhaustion() -> Result<(), SlabError> {
    let mut slab = MidiEventSlab::with_capacity(1)?;
    let event = MidiEvent::new(
        4,
        0,
        MidiMessageKind::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        },
    )?;

    let h1 = slab.alloc(event)?;
    assert_eq!(slab.alloc(event), Err(SlabError::PoolExhausted));
    assert_eq!(slab.stats().pool_exhausted_count, 1);

    let _ = slab.free(h1)?;
    assert_eq!(slab.free(h1), Err(SlabError::DoubleFree));

    let h2 = slab.alloc(event)?;
    assert_eq!(slab.get(h1), Err(SlabError::InvalidHandle));
    assert_eq!(slab.free(h1), Err(SlabError::InvalidHandle));
    assert!(slab.stats().stale_handle_rejects >= 2);
    let _ = slab.free(h2)?;
    Ok(())
}

#[test]
fn block_queue_sorts_by_timestamp_and_sequence() -> Result<(), SlabError> {
    let mut slab = MidiEventSlab::with_capacity(8)?;
    let mut queue = AudioBlockMidiQueue::with_capacity(8, 256)?;
    let initial_queue_cap = queue.backing_capacity();

    let e_late = MidiEvent::new(
        120,
        0,
        MidiMessageKind::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        },
    )?;
    let e_early_a = MidiEvent::new(
        16,
        0,
        MidiMessageKind::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
    )?;
    let e_early_b = MidiEvent::new(
        16,
        0,
        MidiMessageKind::ControlChange {
            channel: 0,
            controller: 1,
            value: 64,
        },
    )?;
    let e_mid = MidiEvent::new(
        64,
        0,
        MidiMessageKind::PitchBend {
            channel: 0,
            value: 8192,
        },
    )?;

    let _ = queue.push_event(&mut slab, e_late)?;
    let _ = queue.push_event(&mut slab, e_early_a)?;
    let _ = queue.push_event(&mut slab, e_early_b)?;
    let _ = queue.push_event(&mut slab, e_mid)?;

    let out_of_range = MidiEvent::new(256, 0, MidiMessageKind::SystemReset)?;
    assert_eq!(
        queue.push_event(&mut slab, out_of_range),
        Err(SlabError::TimestampOutOfBlock {
            sample_offset: 256,
            block_frames: 256,
        })
    );

    let drained = queue.drain_sorted(&mut slab)?;
    assert_eq!(drained, vec![e_early_a, e_early_b, e_mid, e_late]);
    assert_eq!(queue.backing_capacity(), initial_queue_cap);
    assert_eq!(slab.active_count(), 0);
    Ok(())
}

#[test]
fn overflow_evicts_low_priority_and_preserves_note_off_and_all_notes_off() -> Result<(), SlabError>
{
    let mut slab = MidiEventSlab::with_capacity(8)?;
    let mut queue = AudioBlockMidiQueue::with_capacity(3, 128)?;

    let cc_mod = MidiEvent::new(
        5,
        0,
        MidiMessageKind::ControlChange {
            channel: 0,
            controller: 1,
            value: 32,
        },
    )?;
    let note_on = MidiEvent::new(
        10,
        0,
        MidiMessageKind::NoteOn {
            channel: 0,
            note: 60,
            velocity: 110,
        },
    )?;
    let note_off_zero_vel = MidiEvent::new(
        20,
        0,
        MidiMessageKind::NoteOn {
            channel: 0,
            note: 60,
            velocity: 0,
        },
    )?;
    let all_notes_off = MidiEvent::new(
        30,
        0,
        MidiMessageKind::ControlChange {
            channel: 0,
            controller: 123,
            value: 0,
        },
    )?;
    let note_off_explicit = MidiEvent::new(
        40,
        0,
        MidiMessageKind::NoteOff {
            channel: 0,
            note: 64,
            velocity: 64,
        },
    )?;

    assert_eq!(note_off_zero_vel.priority(), MidiPriority::NoteOff);
    assert_eq!(all_notes_off.priority(), MidiPriority::PanicControl);

    let _ = queue.push_event(&mut slab, cc_mod)?;
    let _ = queue.push_event(&mut slab, note_on)?;
    let _ = queue.push_event(&mut slab, note_off_zero_vel)?;

    let _ = queue.push_event(&mut slab, all_notes_off)?;
    let _ = queue.push_event(&mut slab, note_off_explicit)?;

    let metrics = queue.overflow_metrics();
    assert_eq!(metrics.dropped_evicted, 2);
    assert_eq!(metrics.protected_retained, 3);

    let extra_cc = MidiEvent::new(
        50,
        0,
        MidiMessageKind::ControlChange {
            channel: 0,
            controller: 7,
            value: 100,
        },
    )?;
    assert_eq!(
        queue.push_event(&mut slab, extra_cc),
        Err(SlabError::BlockQueueFull)
    );
    assert_eq!(queue.overflow_metrics().dropped_incoming, 1);

    let drained = queue.drain_sorted(&mut slab)?;
    assert_eq!(
        drained,
        vec![note_off_zero_vel, all_notes_off, note_off_explicit]
    );
    assert_eq!(slab.active_count(), 0);
    Ok(())
}

#[test]
fn sysex_fragment_split_and_reassembly_roundtrip() -> Result<(), SlabError> {
    let mut payload = Vec::with_capacity(80);
    payload.push(0xF0);
    for idx in 0..78u8 {
        payload.push(idx & 0x7F);
    }
    payload.push(0xF7);

    let fragments = split_sysex_payload(42, &payload)?;
    assert_eq!(fragments.len(), 3);

    let mut reassembler = SysExReassembler::new(8)?;
    let r0 = reassembler.push_fragment(fragments[0])?;
    assert_eq!(
        r0,
        SysExReassemblyResult::Pending {
            stream_id: 42,
            received: 1,
            total: 3,
        }
    );
    let r1 = reassembler.push_fragment(fragments[1])?;
    assert_eq!(
        r1,
        SysExReassemblyResult::Pending {
            stream_id: 42,
            received: 2,
            total: 3,
        }
    );
    assert!(matches!(
        reassembler.finish_all_check(),
        Err(SlabError::SysExIncomplete {
            stream_id: 42,
            received: 2,
            total: 3,
        })
    ));

    let r2 = reassembler.push_fragment(fragments[2])?;
    assert_eq!(
        r2,
        SysExReassemblyResult::Complete {
            stream_id: 42,
            payload,
        }
    );
    reassembler.finish_all_check()?;
    Ok(())
}

#[test]
fn sysex_validation_rejects_bad_order_and_corrupt_frames() -> Result<(), SlabError> {
    let bad_no_end = [0xF0, 0x01, 0x02, 0x03];
    assert!(split_sysex_payload(1, &bad_no_end).is_err());

    let bad_msb = [0xF0, 0x01, 0x80, 0xF7];
    assert_eq!(
        split_sysex_payload(2, &bad_msb),
        Err(SlabError::InvalidDataByte(0x80))
    );

    let mut valid = vec![0xF0];
    for idx in 0..40u8 {
        valid.push(idx & 0x7F);
    }
    valid.push(0xF7);
    let fragments = split_sysex_payload(9, &valid)?;

    let mut reassembler = SysExReassembler::new(4)?;
    assert_eq!(
        reassembler.push_fragment(fragments[1]),
        Err(SlabError::SysExSequenceMismatch {
            stream_id: 9,
            required_index: 0,
            actual_index: 1,
        })
    );

    let mut small_limit = SysExReassembler::new(1)?;
    assert_eq!(
        small_limit.push_fragment(fragments[0]),
        Err(SlabError::SysExTooLarge {
            total_fragments: 2,
            max_fragments: 1,
        })
    );

    let _ = reassembler.push_fragment(fragments[0])?;
    let aborted = reassembler.abort_incomplete_streams();
    assert_eq!(aborted, vec![9]);
    Ok(())
}

#[test]
fn midi_validation_and_chinese_error_messages() {
    let bad_ch = MidiEvent::new(
        0,
        0,
        MidiMessageKind::NoteOn {
            channel: 16,
            note: 60,
            velocity: 100,
        },
    );
    assert_eq!(bad_ch, Err(SlabError::InvalidChannel(16)));
    if let Err(err) = bad_ch {
        assert!(err.to_string().contains("通道"));
    }

    let bad_pb = MidiEvent::new(
        0,
        0,
        MidiMessageKind::PitchBend {
            channel: 0,
            value: 16384,
        },
    );
    assert_eq!(bad_pb, Err(SlabError::InvalidPitchBend(16384)));
    if let Err(err) = bad_pb {
        assert!(err.to_string().contains("弯音轮"));
    }

    let cap_err = MidiEventSlab::with_capacity(0);
    if let Err(err) = cap_err {
        assert!(err.to_string().contains("容量"));
    }
}

#[test]
fn audit_report_and_full_block_pipeline() -> Result<(), SlabError> {
    let mut slab = MidiEventSlab::with_capacity(6)?;
    let mut queue = AudioBlockMidiQueue::with_capacity(6, 64)?;
    let mut reassembler = SysExReassembler::with_default_limit();

    let payload = [0xF0, 0x7D, 0x10, 0x20, 0xF7];
    let frags = split_sysex_payload(7, &payload)?;
    let e_sysex = MidiEvent::new(32, 0, frags[0])?;
    let e_reset = MidiEvent::new(8, 0, MidiMessageKind::SystemReset)?;

    let _ = queue.push_event(&mut slab, e_sysex)?;
    let _ = queue.push_event(&mut slab, e_reset)?;

    let report = build_audit_report(&slab, &queue, &reassembler)?;
    assert_eq!(report.stats.active_slots, 2);
    assert_eq!(report.overflow.protected_retained, 1);

    let drained = queue.drain_sorted(&mut slab)?;
    assert_eq!(drained[0], e_reset);
    assert_eq!(drained[1], e_sysex);

    let res = reassembler.push_fragment(drained[1].kind)?;
    assert_eq!(
        res,
        SysExReassemblyResult::Complete {
            stream_id: 7,
            payload: payload.to_vec(),
        }
    );
    slab.validate_invariants()?;
    assert_eq!(slab.active_count(), 0);
    Ok(())
}
