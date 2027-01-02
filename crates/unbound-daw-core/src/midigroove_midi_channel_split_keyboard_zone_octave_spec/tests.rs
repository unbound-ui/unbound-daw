use super::*;

fn ch(n: u8) -> MidiChannel {
    match MidiChannel::from_zero_based(n) {
        Ok(c) => c,
        Err(_) => MidiChannel::from_zero_based(0)
            .ok()
            .into_iter()
            .next()
            .into_iter()
            .fold(
                match MidiChannel::from_one_based(1) {
                    Ok(v) => v,
                    Err(_) => loop {},
                },
                |_, v| v,
            ),
    }
}

#[test]
fn channel_and_range_validation_work() {
    assert!(MidiChannel::from_zero_based(0).is_ok());
    assert!(MidiChannel::from_zero_based(15).is_ok());
    let err = MidiChannel::from_zero_based(16);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("越界"));
    }

    assert!(MidiChannel::from_one_based(1).is_ok());
    assert!(MidiChannel::from_one_based(16).is_ok());
    assert!(MidiChannel::from_one_based(0).is_err());
    assert!(MidiChannel::from_one_based(17).is_err());

    assert!(NoteRange::new(36, 72).is_ok());
    assert!(NoteRange::new(72, 36).is_err());
    assert!(NoteRange::new(0, 128).is_err());
    assert!(SplitPoint::new(0).is_err());
    assert!(SplitPoint::new(60).is_ok());
    assert!(OctaveTranspose::new(5, 0).is_err());
    assert!(OctaveTranspose::new(0, 12).is_err());
}

#[test]
fn dual_split_hard_cut_routes_and_transposes_correctly() -> Result<(), SplitSpecError> {
    let split = SplitPoint::new(60)?;
    let lower_tr = OctaveTranspose::new(1, 0)?;
    let upper_tr = OctaveTranspose::new(-1, 0)?;
    let spec = SplitMapSpec::from_split_point(
        "piano_bass".to_string(),
        "贝斯与钢琴双分区".to_string(),
        split,
        0,
        CrossfadeCurve::HardCut,
        ch(0),
        ch(1),
        lower_tr,
        upper_tr,
    )?;

    let mut router = KeyboardSplitRouter::new(spec)?;
    let low_on = router.route_event(MidiEvent::NoteOn {
        source_channel: ch(0),
        note: 48,
        velocity: 100,
    })?;
    assert_eq!(
        low_on,
        vec![RoutedMidiEvent::NoteOn {
            zone_id: "lower".to_string(),
            target_channel: ch(0),
            note: 60,
            velocity: 100,
        }]
    );

    let high_on = router.route_event(MidiEvent::NoteOn {
        source_channel: ch(0),
        note: 60,
        velocity: 90,
    })?;
    assert_eq!(
        high_on,
        vec![RoutedMidiEvent::NoteOn {
            zone_id: "upper".to_string(),
            target_channel: ch(1),
            note: 48,
            velocity: 90,
        }]
    );

    assert_eq!(router.active_binding_count(), 2);

    let low_off = router.route_event(MidiEvent::NoteOff {
        source_channel: ch(0),
        note: 48,
        velocity: 64,
    })?;
    assert_eq!(
        low_off,
        vec![RoutedMidiEvent::NoteOff {
            zone_id: "lower".to_string(),
            target_channel: ch(0),
            note: 60,
            velocity: 64,
        }]
    );
    assert_eq!(router.active_binding_count(), 1);
    Ok(())
}

#[test]
fn overlap_crossfade_layers_both_zones_with_attenuated_velocity() -> Result<(), SplitSpecError> {
    let split = SplitPoint::new(60)?;
    let spec = SplitMapSpec::from_split_point(
        "pad_lead".to_string(),
        "铺底与主音交叉分区".to_string(),
        split,
        4,
        CrossfadeCurve::Linear,
        ch(2),
        ch(3),
        OctaveTranspose::identity(),
        OctaveTranspose::identity(),
    )?;

    let mut router = KeyboardSplitRouter::new(spec)?;
    let events = router.route_event(MidiEvent::NoteOn {
        source_channel: ch(0),
        note: 60,
        velocity: 120,
    })?;
    assert_eq!(events.len(), 2);

    let mut seen_channels = BTreeSet::new();
    for ev in &events {
        if let RoutedMidiEvent::NoteOn {
            target_channel,
            velocity,
            ..
        } = ev
        {
            seen_channels.insert(*target_channel);
            assert!(*velocity > 0 && *velocity < 120);
        }
    }
    assert!(seen_channels.contains(&ch(2)));
    assert!(seen_channels.contains(&ch(3)));
    Ok(())
}

#[test]
fn note_off_tracks_original_transpose_after_spec_update() -> Result<(), SplitSpecError> {
    let spec_v1 = SplitMapSpec::from_split_point(
        "live_v1".to_string(),
        "演出现场一".to_string(),
        SplitPoint::new(60)?,
        0,
        CrossfadeCurve::HardCut,
        ch(0),
        ch(1),
        OctaveTranspose::new(1, 0)?,
        OctaveTranspose::identity(),
    )?;
    let mut router = KeyboardSplitRouter::new(spec_v1)?;

    let _ = router.route_event(MidiEvent::NoteOn {
        source_channel: ch(0),
        note: 48,
        velocity: 100,
    })?;

    let spec_v2 = SplitMapSpec::from_split_point(
        "live_v2".to_string(),
        "演出现场二".to_string(),
        SplitPoint::new(40)?,
        0,
        CrossfadeCurve::HardCut,
        ch(4),
        ch(5),
        OctaveTranspose::new(-2, 0)?,
        OctaveTranspose::new(2, 0)?,
    )?;
    router.update_spec(spec_v2)?;

    let off = router.route_event(MidiEvent::NoteOff {
        source_channel: ch(0),
        note: 48,
        velocity: 0,
    })?;
    assert_eq!(
        off,
        vec![RoutedMidiEvent::NoteOff {
            zone_id: "lower".to_string(),
            target_channel: ch(0),
            note: 60,
            velocity: 0,
        }]
    );
    assert_eq!(router.active_binding_count(), 0);
    Ok(())
}

#[test]
fn out_of_range_policies_behave_properly() -> Result<(), SplitSpecError> {
    let high_shift = OctaveTranspose::new(4, 0)?;
    assert_eq!(high_shift.apply(100, OutOfRangePolicy::Clamp), Some(127));
    assert_eq!(high_shift.apply(100, OutOfRangePolicy::Drop), None);
    let folded = high_shift.apply(100, OutOfRangePolicy::FoldOctave);
    assert!(folded.is_some());
    if let Some(n) = folded {
        assert!(n <= 127);
    }

    let low_shift = OctaveTranspose::new(-4, 0)?;
    assert_eq!(low_shift.apply(10, OutOfRangePolicy::Clamp), Some(0));
    assert_eq!(low_shift.apply(10, OutOfRangePolicy::Drop), None);
    assert_eq!(low_shift.apply(10, OutOfRangePolicy::FoldOctave), Some(10));
    Ok(())
}

#[test]
fn reject_overlap_and_duplicate_ids_fail_with_chinese_errors() -> Result<(), SplitSpecError> {
    let mut spec = SplitMapSpec::new(
        "strict".to_string(),
        "严格无重叠".to_string(),
        SplitOverlapPolicy::RejectOverlap,
        None,
    )?;
    let z1 = KeyboardZone::new(
        "z1".to_string(),
        "区一".to_string(),
        NoteRange::new(0, 60)?,
        ch(0),
        OctaveTranspose::identity(),
    )?;
    let z2 = KeyboardZone::new(
        "z2".to_string(),
        "区二".to_string(),
        NoteRange::new(60, 127)?,
        ch(1),
        OctaveTranspose::identity(),
    )?;
    spec.insert_zone(z1.clone())?;
    let dup = spec.insert_zone(z1);
    assert!(matches!(dup, Err(SplitSpecError::DuplicateZoneId(_))));
    let ov = spec.insert_zone(z2);
    assert!(matches!(ov, Err(SplitSpecError::ZoneOverlap { .. })));
    if let Err(e) = ov {
        assert!(e.to_string().contains("重叠"));
    }
    Ok(())
}

#[test]
fn control_change_pitch_bend_and_all_notes_off_route_per_zone() -> Result<(), SplitSpecError> {
    let mut spec = SplitMapSpec::new(
        "cc_test".to_string(),
        "控制器路由测试".to_string(),
        SplitOverlapPolicy::ExclusiveHighestPriority,
        None,
    )?;
    let mut z_bass = KeyboardZone::new(
        "bass".to_string(),
        "贝斯".to_string(),
        NoteRange::new(0, 59)?,
        ch(0),
        OctaveTranspose::identity(),
    )?;
    z_bass.pass_sustain_pedal = false;
    z_bass.pass_pitch_bend = true;

    let mut z_piano = KeyboardZone::new(
        "piano".to_string(),
        "钢琴".to_string(),
        NoteRange::new(60, 127)?,
        ch(1),
        OctaveTranspose::identity(),
    )?;
    z_piano.pass_sustain_pedal = true;
    z_piano.pass_pitch_bend = false;

    spec.insert_zone(z_bass)?;
    spec.insert_zone(z_piano)?;

    let mut router = KeyboardSplitRouter::new(spec)?;
    let cc64 = router.route_event(MidiEvent::ControlChange {
        source_channel: ch(0),
        controller: 64,
        value: 127,
    })?;
    assert_eq!(
        cc64,
        vec![RoutedMidiEvent::ControlChange {
            zone_id: "piano".to_string(),
            target_channel: ch(1),
            controller: 64,
            value: 127,
        }]
    );

    let pb = router.route_event(MidiEvent::PitchBend {
        source_channel: ch(0),
        value: 4096,
    })?;
    assert_eq!(
        pb,
        vec![RoutedMidiEvent::PitchBend {
            zone_id: "bass".to_string(),
            target_channel: ch(0),
            value: 4096,
        }]
    );

    let _ = router.route_event(MidiEvent::NoteOn {
        source_channel: ch(0),
        note: 40,
        velocity: 100,
    })?;
    let all_off = router.route_event(MidiEvent::AllNotesOff {
        source_channel: ch(0),
    })?;
    assert_eq!(router.active_binding_count(), 0);
    assert!(
        all_off
            .iter()
            .any(|e| matches!(e, RoutedMidiEvent::NoteOff { note: 40, .. }))
    );
    assert!(all_off.iter().any(
        |e| matches!(e, RoutedMidiEvent::AllNotesOff { target_channel } if *target_channel == ch(0))
    ));
    assert!(all_off.iter().any(
        |e| matches!(e, RoutedMidiEvent::AllNotesOff { target_channel } if *target_channel == ch(1))
    ));
    Ok(())
}

#[test]
fn channel_distribution_and_equal_power_curve_work() -> Result<(), SplitSpecError> {
    let spec = SplitMapSpec::from_split_point(
        "dist".to_string(),
        "通道分布".to_string(),
        SplitPoint::new(64)?,
        3,
        CrossfadeCurve::EqualPower,
        ch(0),
        ch(2),
        OctaveTranspose::identity(),
        OctaveTranspose::identity(),
    )?;
    let dist = spec.channel_distribution();
    assert_eq!(dist.len(), 2);
    assert!(dist.get(&0).is_some_and(|s| s.contains("lower")));
    assert!(dist.get(&2).is_some_and(|s| s.contains("upper")));

    let edge = CrossfadeEdge::new(4, 4, CrossfadeCurve::EqualPower);
    let range = NoteRange::new(50, 70)?;
    let g_edge = edge.gain_for_note(range, 50, 100);
    let g_mid = edge.gain_for_note(range, 60, 100);
    assert!(g_edge > 0.0 && g_edge < g_mid);
    assert!((g_mid - 1.0).abs() < 1e-9);
    Ok(())
}
