use super::{
    FilterDisposition, FilterPolarity, MidiNoteEvent, NoteFilterError, NoteFilterSpec,
    NoteFilterTracker, NoteKey, VelocityGateMode, audit_stream, canonical_ppq,
    default_max_active_voices, normalize_tick_to_ppq960,
};

#[test]
fn canonical_defaults_match_ppq_960_contract() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(default_max_active_voices(), 512);
    let spec = NoteFilterSpec::pass_all();
    assert_eq!(spec.validate(), Ok(()));
    assert_eq!(spec.min_pitch, 0);
    assert_eq!(spec.max_pitch, 127);
    assert_eq!(spec.channel_mask, u16::MAX);
}

#[test]
fn invalid_spec_returns_chinese_error_messages() {
    let mut bad_pitch = NoteFilterSpec::pass_all();
    bad_pitch.min_pitch = 80;
    bad_pitch.max_pitch = 60;
    let err = match NoteFilterTracker::new(bad_pitch) {
        Err(e) => e,
        Ok(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        err,
        NoteFilterError::InvalidPitchRange {
            min_pitch: 80,
            max_pitch: 60,
        }
    );
    assert!(err.to_string().contains("音高键区下限"));

    let mut bad_vel = NoteFilterSpec::pass_all();
    bad_vel.min_velocity = 100;
    bad_vel.max_velocity = 50;
    let err_vel = match NoteFilterTracker::new(bad_vel) {
        Err(e) => e,
        Ok(_) => {
            assert!(false);
            return;
        }
    };
    assert!(err_vel.to_string().contains("力度门限下限"));

    let mut bad_voices = NoteFilterSpec::pass_all();
    bad_voices.max_active_voices = 0;
    let err_voices = match NoteFilterTracker::new(bad_voices) {
        Err(e) => e,
        Ok(_) => {
            assert!(false);
            return;
        }
    };
    assert!(err_voices.to_string().contains("活动发声追踪上限"));
}

#[test]
fn pitch_range_pass_and_block_polarities_filter_correctly() {
    let mut pass_spec = NoteFilterSpec::pass_all();
    pass_spec.min_pitch = 48;
    pass_spec.max_pitch = 72;
    pass_spec.pitch_polarity = FilterPolarity::PassInside;
    let mut tracker = match NoteFilterTracker::new(pass_spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let low = tracker.process_event(MidiNoteEvent::note_on(0, 0, 36, 100));
    assert_eq!(
        low.map(|o| (o.emitted.len(), o.disposition)),
        Ok((0, FilterDisposition::FilteredPitchRange))
    );

    let mid = tracker.process_event(MidiNoteEvent::note_on(10, 0, 60, 100));
    assert_eq!(
        mid.map(|o| (o.emitted.len(), o.disposition)),
        Ok((1, FilterDisposition::Passed))
    );
    assert!(tracker.is_note_active(0, 60));

    let low_off = tracker.process_event(MidiNoteEvent::note_off(20, 0, 36, 0));
    assert_eq!(
        low_off.map(|o| (o.emitted.len(), o.disposition)),
        Ok((0, FilterDisposition::SuppressedOrphanNoteOff))
    );

    let mut block_spec = NoteFilterSpec::pass_all();
    block_spec.min_pitch = 48;
    block_spec.max_pitch = 72;
    block_spec.pitch_polarity = FilterPolarity::BlockInside;
    let mut block_tracker = match NoteFilterTracker::new(block_spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        block_tracker
            .process_event(MidiNoteEvent::note_on(0, 0, 60, 90))
            .map(|o| o.disposition),
        Ok(FilterDisposition::FilteredPitchRange)
    );
    assert_eq!(
        block_tracker
            .process_event(MidiNoteEvent::note_on(5, 0, 84, 90))
            .map(|o| o.disposition),
        Ok(FilterDisposition::Passed)
    );
}

#[test]
fn velocity_gate_drop_and_clamp_modes() {
    let mut drop_spec = NoteFilterSpec::pass_all();
    drop_spec.min_velocity = 40;
    drop_spec.max_velocity = 110;
    drop_spec.velocity_mode = VelocityGateMode::Drop;
    let mut drop_tracker = match NoteFilterTracker::new(drop_spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        drop_tracker
            .process_event(MidiNoteEvent::note_on(0, 1, 64, 25))
            .map(|o| o.disposition),
        Ok(FilterDisposition::FilteredVelocityGate)
    );
    assert_eq!(
        drop_tracker
            .process_event(MidiNoteEvent::note_off(50, 1, 64, 0))
            .map(|o| o.disposition),
        Ok(FilterDisposition::SuppressedOrphanNoteOff)
    );

    let mut clamp_spec = drop_spec;
    clamp_spec.velocity_mode = VelocityGateMode::Clamp;
    let mut clamp_tracker = match NoteFilterTracker::new(clamp_spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let clamped_low = match clamp_tracker.process_event(MidiNoteEvent::note_on(0, 1, 64, 15)) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        clamped_low.disposition,
        FilterDisposition::PassedVelocityClamped {
            original_velocity: 15,
            effective_velocity: 40,
        }
    );
    assert_eq!(clamped_low.emitted[0], MidiNoteEvent::note_on(0, 1, 64, 40));
    assert_eq!(clamp_tracker.telemetry().clamped_note_on, 1);

    let clamped_high = match clamp_tracker.process_event(MidiNoteEvent::note_on(10, 1, 67, 127)) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        clamped_high.emitted[0],
        MidiNoteEvent::note_on(10, 1, 67, 110)
    );
}

#[test]
fn dynamic_spec_change_never_causes_stuck_note() {
    let mut spec = NoteFilterSpec::pass_all();
    spec.min_pitch = 40;
    spec.max_pitch = 90;
    let mut tracker = match NoteFilterTracker::new(spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(
        tracker
            .process_event(MidiNoteEvent::note_on(0, 0, 60, 100))
            .is_ok()
    );
    assert_eq!(tracker.active_voice_count(), 1);

    let mut tightened = spec;
    tightened.min_pitch = 72;
    tightened.max_pitch = 96;
    assert_eq!(tracker.update_spec(tightened, 100), Ok(()));

    let off = match tracker.process_event(MidiNoteEvent::note_off(200, 0, 60, 64)) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(off.emitted.len(), 1);
    assert_eq!(
        off.disposition,
        FilterDisposition::PassedNoteOffForActiveVoice
    );
    assert_eq!(tracker.active_voice_count(), 0);
}

#[test]
fn zero_velocity_note_on_and_retrigger_prevent_hanging_notes() {
    let spec = NoteFilterSpec::pass_all();
    let mut tracker = match NoteFilterTracker::new(spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(
        tracker
            .process_event(MidiNoteEvent::note_on(0, 2, 62, 95))
            .is_ok()
    );
    let retrigger = match tracker.process_event(MidiNoteEvent::note_on(120, 2, 62, 110)) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(retrigger.emitted.len(), 2);
    assert_eq!(retrigger.recovered_stuck_count, 1);
    assert_eq!(retrigger.emitted[0], MidiNoteEvent::note_off(120, 2, 62, 0));
    assert_eq!(
        retrigger.emitted[1],
        MidiNoteEvent::note_on(120, 2, 62, 110)
    );

    let zero_off = match tracker.process_event(MidiNoteEvent::note_on(240, 2, 62, 0)) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        zero_off.emitted,
        vec![MidiNoteEvent::note_off(240, 2, 62, 0)]
    );
    assert_eq!(tracker.active_voice_count(), 0);
    assert_eq!(tracker.telemetry().zero_velocity_converted_off, 1);
    assert_eq!(tracker.telemetry().auto_closed_retrigger, 1);
}

#[test]
fn panic_all_notes_off_and_audit_stream_report_unclosed_keys() {
    let spec = NoteFilterSpec::pass_all();
    let events = vec![
        MidiNoteEvent::note_on(0, 0, 60, 100),
        MidiNoteEvent::note_on(10, 0, 64, 100),
        MidiNoteEvent::note_off(20, 0, 99, 0),
        MidiNoteEvent::note_off(30, 0, 60, 0),
    ];

    let report = match audit_stream(&spec, &events) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let target_key = match NoteKey::new(0, 64) {
        Ok(k) => k,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(report.unclosed_keys.contains(&target_key));
    assert_eq!(report.unclosed_keys.len(), 1);
    assert_eq!(report.orphan_note_off_count, 1);
    assert_eq!(report.passed_event_count, 3);

    let mut tracker = match NoteFilterTracker::new(spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(tracker.process_batch(&events).is_ok());
    let flushed = match tracker.process_event(MidiNoteEvent::all_notes_off(100, 0)) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(flushed.disposition, FilterDisposition::PanicFlushed);
    assert_eq!(flushed.recovered_stuck_count, 1);
    assert_eq!(
        flushed.emitted,
        vec![MidiNoteEvent::note_off(100, 0, 64, 0)]
    );
    assert_eq!(tracker.active_voice_count(), 0);
}

#[test]
fn ppq_normalization_channel_filter_and_non_monotonic_guard() {
    assert_eq!(normalize_tick_to_ppq960(480, 480), Ok(960));
    assert_eq!(normalize_tick_to_ppq960(240, 480), Ok(480));
    assert_eq!(normalize_tick_to_ppq960(960, 960), Ok(960));
    assert_eq!(
        normalize_tick_to_ppq960(100, 0),
        Err(NoteFilterError::InvalidPpq { ppq: 0 })
    );

    let mut ch_spec = NoteFilterSpec::pass_all();
    ch_spec.channel_mask = 1_u16 << 3;
    let mut tracker = match NoteFilterTracker::new(ch_spec) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        tracker
            .process_event(MidiNoteEvent::note_on(100, 0, 60, 90))
            .map(|o| o.disposition),
        Ok(FilterDisposition::FilteredChannel)
    );
    assert_eq!(
        tracker
            .process_event(MidiNoteEvent::note_on(100, 3, 60, 90))
            .map(|o| o.disposition),
        Ok(FilterDisposition::Passed)
    );
    assert_eq!(
        tracker.process_event(MidiNoteEvent::note_off(50, 3, 60, 0)),
        Err(NoteFilterError::NonMonotonicTick {
            previous_tick: 100,
            current_tick: 50,
        })
    );
}
