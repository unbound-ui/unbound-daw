use super::{
    CcCategory, CcChaseMode, CcTimeline, Channel, ChaseError, ChasePolicy, ControlEventKind,
    EmissionPriority, MidiControlEvent, SeekDirection, SeekRestorer, StateKey, StateValue, TrackId,
    Value14Bit, default_ppq,
};

fn must_ok<T, E: core::fmt::Display>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功但返回错误：{err}");
            loop {}
        }
    }
}

#[test]
fn ppq_and_validation_reject_out_of_range_values_with_zh_errors() {
    assert_eq!(default_ppq(), 960);

    let ch_err = Channel::new(16).err();
    assert!(matches!(
        ch_err,
        Some(ChaseError::InvalidChannel { channel: 16 })
    ));
    if let Some(err) = ch_err {
        assert!(err.to_string().contains("无效的 MIDI 通道号"));
    }

    let cc_err = ControlEventKind::cc(128, 64).err();
    assert!(matches!(
        cc_err,
        Some(ChaseError::InvalidCcNumber { cc: 128 })
    ));

    let val_err = ControlEventKind::cc(1, 128).err();
    assert!(matches!(
        val_err,
        Some(ChaseError::InvalidCcValue { value: 128 })
    ));

    let pair_err = ControlEventKind::cc_pair_14bit(1, 40, 1000).err();
    assert!(matches!(
        pair_err,
        Some(ChaseError::InvalidCcPair {
            msb_cc: 1,
            lsb_cc: 40
        })
    ));

    let v14 = must_ok(Value14Bit::from_msb_lsb(64, 32));
    assert_eq!(v14.msb(), 64);
    assert_eq!(v14.lsb(), 32);
    assert_eq!(v14.get(), (64 << 7) | 32);

    let pb_err = ControlEventKind::pitch_bend(-8193).err();
    assert!(matches!(
        pb_err,
        Some(ChaseError::InvalidPitchBend { value: -8193 })
    ));
}

#[test]
fn seek_restores_latest_cc_in_hardware_priority_order() {
    let policy = ChasePolicy::daw_standard();
    let mut timeline = CcTimeline::new();
    let track = TrackId::new(1);
    let ch = must_ok(Channel::new(0));

    must_ok(timeline.insert(
        MidiControlEvent::new(1, track, ch, 0, 0, must_ok(ControlEventKind::cc(0, 2))),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(2, track, ch, 0, 1, must_ok(ControlEventKind::cc(32, 5))),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(
            3,
            track,
            ch,
            120,
            0,
            must_ok(ControlEventKind::program_change(42, None, None)),
        ),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(4, track, ch, 240, 0, must_ok(ControlEventKind::cc(7, 90))),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(5, track, ch, 480, 0, must_ok(ControlEventKind::cc(7, 112))),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(
            6,
            track,
            ch,
            480,
            1,
            must_ok(ControlEventKind::pitch_bend(2048)),
        ),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(7, track, ch, 960, 0, must_ok(ControlEventKind::cc(7, 40))),
        &policy,
    ));

    let mut restorer = SeekRestorer::new();
    let plan = must_ok(restorer.apply_seek(&timeline, 0, 960, false, &policy));
    assert_eq!(plan.direction, SeekDirection::Forward);
    assert_eq!(plan.report.emitted_count, 5);
    assert_eq!(plan.emissions[0].priority, EmissionPriority::BankSelect);
    assert_eq!(plan.emissions[1].priority, EmissionPriority::BankSelect);
    assert_eq!(plan.emissions[2].priority, EmissionPriority::ProgramChange);
    assert_eq!(
        plan.emissions[3].priority,
        EmissionPriority::VolumePanExpression
    );
    assert_eq!(plan.emissions[4].priority, EmissionPriority::PitchBend);
    assert_eq!(
        restorer
            .snapshot_for(track, ch)
            .and_then(|s| s.get(&StateKey::Cc(7))),
        Some(&StateValue::U8(112))
    );
}

#[test]
fn reset_all_controllers_resets_performance_but_preserves_volume_and_program() {
    let policy = ChasePolicy::daw_standard();
    let mut timeline = CcTimeline::new();
    let track = TrackId::new(2);
    let ch = must_ok(Channel::new(1));

    must_ok(timeline.insert(
        MidiControlEvent::new(10, track, ch, 0, 0, must_ok(ControlEventKind::cc(7, 108))),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(11, track, ch, 100, 0, must_ok(ControlEventKind::cc(1, 95))),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(
            12,
            track,
            ch,
            100,
            1,
            must_ok(ControlEventKind::cc(64, 127)),
        ),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(
            13,
            track,
            ch,
            120,
            0,
            must_ok(ControlEventKind::pitch_bend(4096)),
        ),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(14, track, ch, 240, 0, must_ok(ControlEventKind::cc(121, 0))),
        &policy,
    ));

    let restorer = SeekRestorer::new();
    let plan = must_ok(restorer.plan_seek(&timeline, 0, 480, false, &policy));
    assert_eq!(plan.report.reset_all_controllers_hits, 1);
    assert!(plan.report.default_resets_emitted >= 3);

    let mut found_vol = None;
    let mut found_mod = None;
    let mut found_sustain = None;
    let mut found_pb = None;
    for ev in &plan.emissions {
        match &ev.kind {
            ControlEventKind::Cc { cc, value } if cc.get() == 7 => found_vol = Some(value.get()),
            ControlEventKind::Cc { cc, value } if cc.get() == 1 => found_mod = Some(value.get()),
            ControlEventKind::Cc { cc, value } if cc.get() == 64 => {
                found_sustain = Some(value.get())
            }
            ControlEventKind::PitchBend { value } => found_pb = Some(*value),
            _ => {}
        }
    }
    assert_eq!(found_vol, Some(108));
    assert_eq!(found_mod, Some(0));
    assert_eq!(found_sustain, Some(0));
    assert_eq!(found_pb, Some(0));
}

#[test]
fn dedup_and_backward_seek_sustain_release_work_deterministically() {
    let policy = ChasePolicy::daw_standard();
    let mut timeline = CcTimeline::new();
    let track = TrackId::new(3);
    let ch = must_ok(Channel::new(0));

    must_ok(timeline.insert(
        MidiControlEvent::new(
            20,
            track,
            ch,
            100,
            0,
            must_ok(ControlEventKind::cc(64, 127)),
        ),
        &policy,
    ));

    let mut restorer = SeekRestorer::new();
    let first = must_ok(restorer.apply_seek(&timeline, 0, 480, false, &policy));
    assert_eq!(first.emissions.len(), 1);

    let second = must_ok(restorer.apply_seek(&timeline, 480, 720, false, &policy));
    assert_eq!(second.emissions.len(), 0);
    assert_eq!(second.report.dedup_suppressed_count, 1);

    let back = must_ok(restorer.apply_seek(&timeline, 720, 50, false, &policy));
    assert_eq!(back.direction, SeekDirection::Backward);
    assert_eq!(back.emissions.len(), 1);
    assert!(back.emissions[0].is_default_reset);
    assert_eq!(back.emissions[0].kind, must_ok(ControlEventKind::cc(64, 0)));
}

#[test]
fn muted_events_ignored_and_14bit_rpn_nrpn_fingerprints_are_deterministic() {
    let mut policy = ChasePolicy::daw_standard();
    policy.category_overrides.insert(
        CcCategory::EffectsAndControls,
        CcChaseMode::ChaseIfNonDefault,
    );
    let mut timeline = CcTimeline::new();
    let track = TrackId::new(4);
    let ch = must_ok(Channel::new(2));

    must_ok(timeline.insert(
        MidiControlEvent::new(30, track, ch, 0, 0, must_ok(ControlEventKind::cc(74, 64))),
        &policy,
    ));
    must_ok(
        timeline.insert(
            MidiControlEvent::new(31, track, ch, 10, 0, must_ok(ControlEventKind::cc(74, 120)))
                .with_muted(true),
            &policy,
        ),
    );
    must_ok(timeline.insert(
        MidiControlEvent::new(
            32,
            track,
            ch,
            20,
            0,
            must_ok(ControlEventKind::cc_pair_14bit(11, 43, 12345)),
        ),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(
            33,
            track,
            ch,
            30,
            0,
            must_ok(ControlEventKind::rpn_value(0, 0, 12, Some(0))),
        ),
        &policy,
    ));
    must_ok(timeline.insert(
        MidiControlEvent::new(
            34,
            track,
            ch,
            40,
            0,
            must_ok(ControlEventKind::nrpn_value(1, 8, 99, Some(15))),
        ),
        &policy,
    ));

    let restorer = SeekRestorer::new();
    let p1 = must_ok(restorer.plan_seek(&timeline, 0, 960, false, &policy));
    let p2 = must_ok(restorer.plan_seek(&timeline, 0, 960, false, &policy));
    assert_eq!(p1.fingerprint, p2.fingerprint);
    assert_eq!(p1.report.skipped_muted, 1);
    assert_eq!(p1.emissions.len(), 3);
    assert!(p1.report.summary_zh.contains("向前定位"));
}

#[test]
fn duplicate_id_and_limits_and_clip_removal_are_enforced() {
    let mut policy = ChasePolicy::daw_standard();
    policy.max_events_per_track = 2;
    policy.max_total_events = 2;
    let mut timeline = CcTimeline::new();
    let track = TrackId::new(5);
    let ch = must_ok(Channel::new(0));

    must_ok(
        timeline.insert(
            MidiControlEvent::new(100, track, ch, 0, 0, must_ok(ControlEventKind::cc(11, 80)))
                .with_clip(Some(7)),
            &policy,
        ),
    );
    let dup = timeline.insert(
        MidiControlEvent::new(100, track, ch, 10, 0, must_ok(ControlEventKind::cc(11, 90))),
        &policy,
    );
    assert!(matches!(
        dup,
        Err(ChaseError::DuplicateEventId { event_id: 100 })
    ));

    must_ok(
        timeline.insert(
            MidiControlEvent::new(101, track, ch, 20, 0, must_ok(ControlEventKind::cc(11, 95)))
                .with_clip(Some(8)),
            &policy,
        ),
    );
    let overflow = timeline.insert(
        MidiControlEvent::new(
            102,
            track,
            ch,
            30,
            0,
            must_ok(ControlEventKind::cc(11, 100)),
        ),
        &policy,
    );
    assert!(matches!(
        overflow,
        Err(ChaseError::EventLimitExceeded {
            limit: 2,
            actual: 3
        })
    ));

    assert_eq!(timeline.remove_clip(7), 1);
    assert_eq!(timeline.total_events(), 1);
}
