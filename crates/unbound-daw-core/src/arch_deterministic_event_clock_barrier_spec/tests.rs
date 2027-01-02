use super::{
    AudioSlicePayload, AutomationCurve, AutomationPayload, BarrierError, BlockBarrier, EventDomain,
    EventEnvelope, EventPayload, LanePriority, LateEventPolicy, MidiEventKind, MidiPayload,
    SampleClock, SubSampleOffset, TotalOrderKey, compute_sequence_checksum, verify_determinism,
    verify_total_order,
};

fn build_audio_event(
    frame: u64,
    seq_id: u64,
    track_id: u32,
    sample_offset: usize,
    frame_count: u64,
    sub_num: u32,
    quant: u32,
) -> Result<EventEnvelope, BarrierError> {
    let key = TotalOrderKey::new(frame, LanePriority::for_domain(EventDomain::Audio), seq_id);
    let sub = SubSampleOffset::new(sub_num, quant)?;
    let slice = AudioSlicePayload::new(track_id, 2, sample_offset, frame_count, 1.0)?;
    EventEnvelope::new(key, sub, EventPayload::Audio(slice))
}

fn build_midi_event(
    frame: u64,
    seq_id: u64,
    kind: MidiEventKind,
    sub_num: u32,
    quant: u32,
) -> Result<EventEnvelope, BarrierError> {
    let key = TotalOrderKey::new(frame, LanePriority::for_domain(EventDomain::Midi), seq_id);
    let sub = SubSampleOffset::new(sub_num, quant)?;
    let midi = MidiPayload::new(0, 1, kind)?;
    EventEnvelope::new(key, sub, EventPayload::Midi(midi))
}

fn build_automation_event(
    frame: u64,
    seq_id: u64,
    param_id: u32,
    start_value: f64,
    end_value: f64,
    duration_frames: u64,
    curve: AutomationCurve,
) -> Result<EventEnvelope, BarrierError> {
    let key = TotalOrderKey::new(
        frame,
        LanePriority::for_domain(EventDomain::Automation),
        seq_id,
    );
    let sub = SubSampleOffset::zero(16)?;
    let auto_ev = AutomationPayload::new(param_id, start_value, end_value, duration_frames, curve)?;
    EventEnvelope::new(key, sub, EventPayload::Automation(auto_ev))
}

#[test]
fn sample_clock_validation_and_advance() -> Result<(), BarrierError> {
    assert_eq!(
        SampleClock::new(0, 64, 16),
        Err(BarrierError::InvalidSampleRate(0))
    );
    assert_eq!(
        SampleClock::new(48_000, 0, 16),
        Err(BarrierError::InvalidBlockSize(0))
    );
    assert_eq!(
        SampleClock::new(48_000, 64, 0),
        Err(BarrierError::InvalidQuantizationSteps(0))
    );

    let mut clock = SampleClock::new(48_000, 64, 16)?;
    assert_eq!(clock.sample_rate_hz(), 48_000);
    assert_eq!(clock.block_size(), 64);
    assert_eq!(clock.quantization_steps(), 16);
    assert_eq!(clock.current_frame(), 0);
    assert_eq!(clock.block_index(), 0);
    assert_eq!(clock.block_end_frame(), 64);
    assert_eq!(clock.frame_to_nanos(48_000), 1_000_000_000);

    let next = clock.advance_block();
    assert_eq!(next, 64);
    assert_eq!(clock.block_index(), 1);
    assert_eq!(clock.block_end_frame(), 128);

    clock.seek_forward(256)?;
    assert_eq!(clock.current_frame(), 256);
    assert_eq!(clock.block_index(), 4);
    assert_eq!(
        clock.seek_forward(128),
        Err(BarrierError::ClockBackwardSeek {
            current: 256,
            target: 128,
        })
    );
    Ok(())
}

#[test]
fn sub_sample_quantization_and_ordering() -> Result<(), BarrierError> {
    let clock = SampleClock::new(48_000, 64, 16)?;
    let q0 = clock.quantize_sub_sample(0.25)?;
    assert_eq!(q0.frame_carry(), 0);
    assert_eq!(q0.sub_sample().numerator(), 4);
    assert_eq!(q0.sub_sample().denominator(), 16);
    assert!((q0.sub_sample().as_fraction() - 0.25).abs() < 1e-12);

    let q1 = clock.quantize_sub_sample(1.99)?;
    assert_eq!(q1.frame_carry(), 2);
    assert_eq!(q1.sub_sample().numerator(), 0);
    assert_eq!(q1.sub_sample().denominator(), 16);

    assert_eq!(
        clock.quantize_sub_sample(-0.1),
        Err(BarrierError::InvalidSubSampleFloat)
    );
    assert_eq!(
        clock.quantize_sub_sample(f64::NAN),
        Err(BarrierError::InvalidSubSampleFloat)
    );

    let half_a = SubSampleOffset::new(1, 2)?;
    let half_b = SubSampleOffset::new(2, 4)?;
    let quarter = SubSampleOffset::new(1, 4)?;
    assert!(quarter < half_a);
    assert!(half_a < half_b);
    assert_eq!(
        SubSampleOffset::new(4, 4),
        Err(BarrierError::InvalidSubSampleOffset {
            numerator: 4,
            denominator: 4,
        })
    );
    Ok(())
}

#[test]
fn total_order_merges_automation_midi_audio() -> Result<(), BarrierError> {
    let clock = SampleClock::new(48_000, 64, 16)?;
    let mut barrier = BlockBarrier::new(clock, LateEventPolicy::ClampToBlockStart);

    let audio = build_audio_event(16, 1, 7, 0, 16, 2, 16)?;
    let midi = build_midi_event(
        16,
        2,
        MidiEventKind::NoteOn {
            note: 60,
            velocity: 100,
        },
        3,
        16,
    )?;
    let auto_ev = build_automation_event(16, 3, 10, 0.0, 1.0, 16, AutomationCurve::Linear)?;
    let midi_later = build_midi_event(
        16,
        4,
        MidiEventKind::NoteOff {
            note: 60,
            velocity: 64,
        },
        3,
        16,
    )?;

    barrier.enqueue_batch([audio, midi_later, auto_ev, midi])?;
    assert!(barrier.validate_pending_order());
    assert_eq!(barrier.pending_count(), 4);

    let output = barrier.process_next_block()?;
    assert!(verify_total_order(&output.events));
    assert_eq!(output.report.scheduled_count, 4);
    assert_eq!(output.report.automation_count, 1);
    assert_eq!(output.report.midi_count, 2);
    assert_eq!(output.report.audio_count, 1);
    assert_eq!(output.deferred_count, 0);

    let domains: Vec<EventDomain> = output.events.iter().map(|ev| ev.domain()).collect();
    assert_eq!(
        domains,
        vec![
            EventDomain::Automation,
            EventDomain::Midi,
            EventDomain::Midi,
            EventDomain::Audio,
        ]
    );
    assert_eq!(output.events[1].order_key().seq_id(), 2);
    assert_eq!(output.events[2].order_key().seq_id(), 4);
    assert_eq!(
        output.report.checksum,
        compute_sequence_checksum(&output.events)
    );
    Ok(())
}

#[test]
fn cross_block_split_for_audio_and_automation() -> Result<(), BarrierError> {
    let clock = SampleClock::new(48_000, 64, 16)?;
    let mut barrier = BlockBarrier::new(clock, LateEventPolicy::ClampToBlockStart);

    let audio = build_audio_event(48, 10, 1, 100, 96, 0, 16)?;
    let auto_ev = build_automation_event(32, 11, 5, 0.0, 1.0, 128, AutomationCurve::Linear)?;
    barrier.enqueue_batch([audio, auto_ev])?;

    let blocks = barrier.drain_all_blocks()?;
    assert_eq!(blocks.len(), 3);

    assert_eq!(blocks[0].report.block_index, 0);
    assert_eq!(blocks[0].report.split_carried_count, 2);
    assert_eq!(blocks[0].events.len(), 2);
    assert!(blocks[0].events.iter().all(|ev| ev.is_split_fragment()));

    if let EventPayload::Automation(first_auto) = blocks[0].events[0].payload() {
        assert_eq!(first_auto.duration_frames(), 32);
        assert!((first_auto.end_value() - 0.25).abs() < 1e-12);
    } else {
        assert!(false);
    }
    if let EventPayload::Audio(first_audio) = blocks[0].events[1].payload() {
        assert_eq!(first_audio.sample_offset(), 100);
        assert_eq!(first_audio.frame_count(), 16);
    } else {
        assert!(false);
    }

    assert_eq!(blocks[1].report.block_index, 1);
    assert_eq!(blocks[1].report.split_carried_count, 2);
    if let EventPayload::Audio(mid_audio) = blocks[1].events[1].payload() {
        assert_eq!(mid_audio.sample_offset(), 116);
        assert_eq!(mid_audio.frame_count(), 64);
    } else {
        assert!(false);
    }

    assert_eq!(blocks[2].report.block_index, 2);
    assert_eq!(blocks[2].report.split_carried_count, 0);
    if let EventPayload::Automation(last_auto) = blocks[2].events[0].payload() {
        assert_eq!(last_auto.duration_frames(), 32);
        assert!((last_auto.start_value() - 0.75).abs() < 1e-12);
        assert!((last_auto.end_value() - 1.0).abs() < 1e-12);
    } else {
        assert!(false);
    }
    if let EventPayload::Audio(last_audio) = blocks[2].events[1].payload() {
        assert_eq!(last_audio.sample_offset(), 180);
        assert_eq!(last_audio.frame_count(), 16);
        assert_eq!(blocks[2].events[1].fragment_index(), 2);
    } else {
        assert!(false);
    }

    assert!(blocks.iter().all(|b| verify_total_order(&b.events)));
    Ok(())
}

#[test]
fn late_event_clamp_and_drop_policies() -> Result<(), BarrierError> {
    let mut clock_clamp = SampleClock::new(48_000, 64, 16)?;
    clock_clamp.advance_block();
    let mut barrier_clamp = BlockBarrier::new(clock_clamp, LateEventPolicy::ClampToBlockStart);
    let late_midi = build_midi_event(
        10,
        20,
        MidiEventKind::ControlChange {
            controller: 7,
            value: 90,
        },
        5,
        16,
    )?;
    barrier_clamp.enqueue(late_midi.clone())?;

    let clamped = barrier_clamp.process_next_block()?;
    assert_eq!(clamped.report.clamped_late_count, 1);
    assert_eq!(clamped.report.dropped_late_count, 0);
    assert_eq!(clamped.events.len(), 1);
    assert!(clamped.events[0].was_clamped());
    assert_eq!(clamped.events[0].original_frame(), 10);
    assert_eq!(clamped.events[0].order_key().frame(), 64);
    assert_eq!(clamped.events[0].block_frame_offset(), 0);
    assert_eq!(clamped.events[0].sub_sample().numerator(), 0);

    let mut clock_drop = SampleClock::new(48_000, 64, 16)?;
    clock_drop.advance_block();
    let mut barrier_drop = BlockBarrier::new(clock_drop, LateEventPolicy::ClampToBlockStart);
    barrier_drop.set_late_policy(LateEventPolicy::DropLate);
    assert_eq!(barrier_drop.late_policy(), LateEventPolicy::DropLate);
    barrier_drop.enqueue(late_midi)?;

    let dropped = barrier_drop.process_next_block()?;
    assert_eq!(dropped.report.clamped_late_count, 0);
    assert_eq!(dropped.report.dropped_late_count, 1);
    assert!(dropped.events.is_empty());
    assert_eq!(barrier_drop.last_report(), Some(&dropped.report));
    Ok(())
}

#[test]
fn permutation_invariance_determinism_check() -> Result<(), BarrierError> {
    let e1 = build_automation_event(8, 101, 1, 0.2, 0.8, 32, AutomationCurve::Step)?;
    let e2 = build_midi_event(8, 102, MidiEventKind::PitchBend { value: 2048 }, 1, 16)?;
    let e3 = build_audio_event(8, 103, 3, 0, 24, 4, 16)?;
    let e4 = build_automation_event(24, 104, 2, 1.0, 0.5, 16, AutomationCurve::Hold)?;

    let mut b_forward = BlockBarrier::new(
        SampleClock::new(48_000, 64, 16)?,
        LateEventPolicy::ClampToBlockStart,
    );
    b_forward.enqueue_batch([e1.clone(), e2.clone(), e3.clone(), e4.clone()])?;
    let out_forward = b_forward.process_next_block()?;

    let mut b_reverse = BlockBarrier::new(
        SampleClock::new(48_000, 64, 16)?,
        LateEventPolicy::ClampToBlockStart,
    );
    b_reverse.enqueue_batch([e4, e3, e2, e1])?;
    let out_reverse = b_reverse.process_next_block()?;

    assert!(verify_determinism(&out_forward, &out_reverse));
    Ok(())
}

#[test]
fn error_messages_and_boundary_validation() -> Result<(), BarrierError> {
    let dup = build_midi_event(
        0,
        77,
        MidiEventKind::NoteOn {
            note: 64,
            velocity: 80,
        },
        0,
        16,
    )?;
    let mut barrier =
        BlockBarrier::new(SampleClock::new(48_000, 64, 16)?, LateEventPolicy::DropLate);
    barrier.enqueue(dup.clone())?;
    let err = barrier.enqueue(dup);
    assert_eq!(err, Err(BarrierError::DuplicateSequenceId(77)));
    if let Err(ref e) = err {
        let msg = e.to_string();
        assert!(msg.contains("重复的事件序列号"));
    }

    assert_eq!(
        AudioSlicePayload::new(0, 2, 0, 16, f64::INFINITY),
        Err(BarrierError::InvalidGainValue)
    );
    assert_eq!(
        AutomationPayload::new(0, f64::NAN, 1.0, 16, AutomationCurve::Linear),
        Err(BarrierError::InvalidAutomationValue)
    );
    assert_eq!(
        MidiPayload::new(
            0,
            16,
            MidiEventKind::NoteOn {
                note: 60,
                velocity: 100
            }
        ),
        Err(BarrierError::InvalidMidiValue {
            field: "channel",
            value: 16,
        })
    );
    assert_eq!(
        MidiPayload::new(0, 0, MidiEventKind::PitchBend { value: 9000 }),
        Err(BarrierError::InvalidMidiValue {
            field: "pitch_bend",
            value: 9000,
        })
    );
    assert_eq!(
        build_audio_event(0, 88, 1, 0, 0, 0, 16),
        Err(BarrierError::InvalidEventDuration { frame: 0 })
    );
    Ok(())
}
