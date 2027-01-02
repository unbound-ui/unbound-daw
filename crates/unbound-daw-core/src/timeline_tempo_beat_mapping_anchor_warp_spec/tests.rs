use super::{
    AnchorId, BeatMappingConfig, BeatMappingError, BeatMappingWarpMap, BpmBounds, LockedItemId,
    MusicalPosition, SmpteFrameRate, SmptePosition, SourceEvent, SourceEventId, SourceEventKind,
    TailBpmMode, TimeSignature, TimeSignatureMap,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn default_map() -> Result<BeatMappingWarpMap, BeatMappingError> {
    BeatMappingWarpMap::new(BeatMappingConfig::default())
}

#[test]
fn config_and_bounds_validation() -> Result<(), BeatMappingError> {
    let mut bad_tpq = BeatMappingConfig::default();
    bad_tpq.ticks_per_quarter = 100;
    assert!(matches!(
        BeatMappingWarpMap::new(bad_tpq),
        Err(BeatMappingError::InvalidTicksPerQuarter(100))
    ));

    let mut bad_min = BeatMappingConfig::default();
    bad_min.bpm_bounds.min_bpm = 10.0;
    assert!(matches!(
        BeatMappingWarpMap::new(bad_min),
        Err(BeatMappingError::InvalidBpmBounds)
    ));

    let mut bad_max = BeatMappingConfig::default();
    bad_max.bpm_bounds.max_bpm = 500.0;
    assert!(matches!(
        BeatMappingWarpMap::new(bad_max),
        Err(BeatMappingError::InvalidBpmBounds)
    ));

    let mut bad_init = BeatMappingConfig::default();
    bad_init.initial_bpm = 15.0;
    assert!(matches!(
        BeatMappingWarpMap::new(bad_init),
        Err(BeatMappingError::BpmBelowMinimum)
    ));

    let mut bad_anchors = BeatMappingConfig::default();
    bad_anchors.max_anchors = 0;
    assert!(matches!(
        BeatMappingWarpMap::new(bad_anchors),
        Err(BeatMappingError::InvalidConfig(_))
    ));

    let mut bad_delta = BeatMappingConfig::default();
    bad_delta.min_time_delta_seconds = 0.0;
    assert!(matches!(
        BeatMappingWarpMap::new(bad_delta),
        Err(BeatMappingError::InvalidConfig(_))
    ));

    assert!(matches!(
        BpmBounds::new(f64::NAN, 120.0),
        Err(BeatMappingError::NonFiniteParameter(_))
    ));
    Ok(())
}

#[test]
fn smpte_roundtrip_and_validation() -> Result<(), BeatMappingError> {
    for rate in [
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps2997,
        SmpteFrameRate::Fps30,
        SmpteFrameRate::Fps50,
        SmpteFrameRate::Fps5994,
        SmpteFrameRate::Fps60,
    ] {
        let input = 3723.456;
        let smpte = SmptePosition::from_seconds(input, rate)?;
        let back = smpte.to_seconds(rate)?;
        assert!(approx_eq(input, back, 1e-6));
    }

    assert!(matches!(
        SmptePosition::new(0, 60, 0, 0, 0.0, SmpteFrameRate::Fps25),
        Err(BeatMappingError::InvalidSmptePosition)
    ));
    assert!(matches!(
        SmptePosition::new(0, 0, 0, 30, 0.0, SmpteFrameRate::Fps30),
        Err(BeatMappingError::InvalidSmptePosition)
    ));
    assert!(matches!(
        SmptePosition::from_seconds(-1.0, SmpteFrameRate::Fps24),
        Err(BeatMappingError::NegativeTime)
    ));
    assert!(matches!(
        SmptePosition::from_seconds(f64::INFINITY, SmpteFrameRate::Fps24),
        Err(BeatMappingError::NonFiniteParameter(_))
    ));
    Ok(())
}

#[test]
fn time_signature_map_conversions() -> Result<(), BeatMappingError> {
    let mut ts = TimeSignatureMap::new(TimeSignature::new(4, 4)?);
    ts.insert(3, TimeSignature::new(3, 4)?)?;
    ts.insert(5, TimeSignature::new(6, 8)?)?;

    let p1 = MusicalPosition::new(1, 1, 0)?;
    assert_eq!(ts.position_to_ticks(p1, 960)?, 0);

    let p3 = MusicalPosition::new(3, 1, 0)?;
    assert_eq!(ts.position_to_ticks(p3, 960)?, 2 * 4 * 960);

    let p5 = MusicalPosition::new(5, 1, 0)?;
    assert_eq!(ts.position_to_ticks(p5, 960)?, (2 * 4 + 2 * 3) * 960);

    let p6 = MusicalPosition::new(6, 2, 120)?;
    let ticks = ts.position_to_ticks(p6, 960)?;
    let back = ts.ticks_to_position(ticks, 960)?;
    assert_eq!(back, p6);

    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(BeatMappingError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
    assert!(matches!(
        ts.position_to_ticks(MusicalPosition::new(3, 4, 0)?, 960),
        Err(BeatMappingError::InvalidMusicalPosition)
    ));
    Ok(())
}

#[test]
fn source_event_binding_and_lifecycle() -> Result<(), BeatMappingError> {
    let mut map = default_map()?;
    let ev1 = SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        0.0,
        0.9,
        "底鼓瞬态".to_string(),
    )?;
    map.register_source_event(ev1.clone())?;
    assert!(matches!(
        map.register_source_event(ev1),
        Err(BeatMappingError::DuplicateSourceEvent(SourceEventId(1)))
    ));

    let anchor = map.bind_anchor(
        AnchorId(10),
        SourceEventId(1),
        MusicalPosition::origin(),
        true,
    )?;
    assert_eq!(anchor.target_ticks, 0);
    assert!(map.bound_anchor_ids().contains(&AnchorId(10)));

    assert!(matches!(
        map.remove_source_event(SourceEventId(1)),
        Err(BeatMappingError::SourceEventInUse(SourceEventId(1)))
    ));
    assert!(matches!(
        map.bind_anchor(
            AnchorId(11),
            SourceEventId(1),
            MusicalPosition::new(1, 2, 0)?,
            false,
        ),
        Err(BeatMappingError::SourceEventAlreadyBound(SourceEventId(1)))
    ));

    let ev2 = SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::MidiNoteOn,
        2.0,
        0.8,
        "钢琴和弦".to_string(),
    )?;
    map.register_source_event(ev2)?;
    assert!(matches!(
        map.bind_anchor(
            AnchorId(12),
            SourceEventId(2),
            MusicalPosition::origin(),
            false,
        ),
        Err(BeatMappingError::TargetTickAlreadyBound(0))
    ));

    map.unbind_anchor(AnchorId(10))?;
    let removed = map.remove_source_event(SourceEventId(1))?;
    assert_eq!(removed.id, SourceEventId(1));

    assert!(matches!(
        SourceEvent::new(
            SourceEventId(9),
            SourceEventKind::UserTap,
            1.0,
            1.5,
            "越界强度".to_string(),
        ),
        Err(BeatMappingError::InvalidEventStrength)
    ));
    Ok(())
}

#[test]
fn piecewise_tempo_solve_and_roundtrip() -> Result<(), BeatMappingError> {
    let mut map = default_map()?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        0.0,
        1.0,
        "起点".to_string(),
    )?)?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::AudioTransient,
        2.0,
        0.9,
        "第二小节".to_string(),
    )?)?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(3),
        SourceEventKind::MidiNoteOn,
        5.0,
        0.85,
        "第三小节".to_string(),
    )?)?;

    map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(1, 1, 0)?,
        true,
    )?;
    map.bind_anchor(
        AnchorId(2),
        SourceEventId(2),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;
    map.bind_anchor(
        AnchorId(3),
        SourceEventId(3),
        MusicalPosition::new(3, 1, 0)?,
        false,
    )?;

    let report = map.solve_tempo_map()?;
    assert_eq!(report.anchor_count, 3);
    assert_eq!(report.segment_count, 2);
    assert!(approx_eq(map.segments()[0].bpm, 120.0, 1e-6));
    assert!(approx_eq(map.segments()[1].bpm, 80.0, 1e-6));
    assert!(approx_eq(map.tail_bpm(), 80.0, 1e-6));

    assert!(approx_eq(map.bpm_at_seconds(1.0)?, 120.0, 1e-6));
    assert!(approx_eq(map.bpm_at_seconds(3.5)?, 80.0, 1e-6));
    assert!(approx_eq(map.bpm_at_seconds(10.0)?, 80.0, 1e-6));

    for sec in [0.0, 0.5, 1.75, 2.0, 3.25, 5.0, 7.25] {
        let q = map.seconds_to_quarter_beats(sec)?;
        let back = map.quarter_beats_to_seconds(q)?;
        assert!(approx_eq(sec, back, 1e-6));
    }

    assert_eq!(
        map.seconds_to_musical_position(2.0)?,
        MusicalPosition::new(2, 1, 0)?
    );
    assert_eq!(
        map.seconds_to_musical_position(5.0)?,
        MusicalPosition::new(3, 1, 0)?
    );
    assert!(approx_eq(map.ticks_to_seconds(4 * 960)?, 2.0, 1e-6));
    Ok(())
}

#[test]
fn leading_segment_and_tail_revert_mode() -> Result<(), BeatMappingError> {
    let mut cfg = BeatMappingConfig::default();
    cfg.initial_bpm = 110.0;
    cfg.tail_bpm_mode = TailBpmMode::RevertToInitial;
    let mut map = BeatMappingWarpMap::new(cfg)?;

    map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::UserTap,
        3.0,
        0.7,
        "首拍锚点".to_string(),
    )?)?;
    map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;

    let report = map.solve_tempo_map()?;
    assert_eq!(report.segment_count, 1);
    assert!(approx_eq(map.segments()[0].bpm, 80.0, 1e-6));
    assert!(approx_eq(map.tail_bpm(), 110.0, 1e-6));
    Ok(())
}

#[test]
fn monotonicity_and_bpm_bound_protection() -> Result<(), BeatMappingError> {
    let mut map = default_map()?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        2.0,
        0.8,
        "甲".to_string(),
    )?)?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::AudioTransient,
        1.0,
        0.8,
        "乙".to_string(),
    )?)?;

    map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;
    map.bind_anchor(
        AnchorId(2),
        SourceEventId(2),
        MusicalPosition::new(3, 1, 0)?,
        false,
    )?;
    assert!(matches!(
        map.solve_tempo_map(),
        Err(BeatMappingError::NonMonotonicTargetPosition)
    ));

    let mut slow_map = default_map()?;
    slow_map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        0.0,
        0.9,
        "起点".to_string(),
    )?)?;
    slow_map.register_source_event(SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::AudioTransient,
        20.0,
        0.9,
        "过慢".to_string(),
    )?)?;
    slow_map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(1, 1, 0)?,
        false,
    )?;
    slow_map.bind_anchor(
        AnchorId(2),
        SourceEventId(2),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;
    assert!(matches!(
        slow_map.solve_tempo_map(),
        Err(BeatMappingError::BpmBelowMinimum)
    ));

    let mut fast_map = default_map()?;
    fast_map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        0.0,
        0.9,
        "起点".to_string(),
    )?)?;
    fast_map.register_source_event(SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::AudioTransient,
        0.2,
        0.9,
        "过快".to_string(),
    )?)?;
    fast_map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(1, 1, 0)?,
        false,
    )?;
    fast_map.bind_anchor(
        AnchorId(2),
        SourceEventId(2),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;
    assert!(matches!(
        fast_map.solve_tempo_map(),
        Err(BeatMappingError::BpmAboveMaximum)
    ));
    Ok(())
}

#[test]
fn smpte_locked_position_recalculation() -> Result<(), BeatMappingError> {
    let mut map = default_map()?;
    let locked = map.register_smpte_locked_item(LockedItemId(100), 4.0)?;
    assert_eq!(locked.original_ticks, 8 * 960);
    assert_eq!(locked.original_position, MusicalPosition::new(3, 1, 0)?);

    map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        0.0,
        1.0,
        "起点".to_string(),
    )?)?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::AudioTransient,
        4.0,
        0.9,
        "拉伸点".to_string(),
    )?)?;
    map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(1, 1, 0)?,
        true,
    )?;
    map.bind_anchor(
        AnchorId(2),
        SourceEventId(2),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;

    let report = map.solve_tempo_map()?;
    assert_eq!(report.recalculated_locked_count, 1);
    let updated = map
        .locked_items()
        .get(&LockedItemId(100))
        .ok_or(BeatMappingError::LockedItemNotFound(LockedItemId(100)))?;
    assert!(approx_eq(updated.locked_time_seconds, 4.0, 1e-9));
    assert_eq!(updated.locked_smpte, locked.locked_smpte);
    assert_eq!(
        updated.recalculated_position,
        MusicalPosition::new(2, 1, 0)?
    );
    assert_eq!(updated.recalculated_ticks, 4 * 960);
    assert_eq!(updated.tick_delta, -i128::from(4 * 960));

    let rebound = map.rebind_anchor_target(AnchorId(2), MusicalPosition::new(4, 1, 0)?)?;
    assert_eq!(rebound.target_position, MusicalPosition::new(4, 1, 0)?);
    let _ = map.solve_tempo_map()?;
    let after_rebind = map
        .locked_items()
        .get(&LockedItemId(100))
        .ok_or(BeatMappingError::LockedItemNotFound(LockedItemId(100)))?;
    assert_eq!(
        after_rebind.recalculated_position,
        MusicalPosition::new(4, 1, 0)?
    );
    assert_eq!(after_rebind.tick_delta, i128::from(4 * 960));

    let removed = map.remove_smpte_locked_item(LockedItemId(100))?;
    assert_eq!(removed.id, LockedItemId(100));
    Ok(())
}

#[test]
fn empty_anchors_and_time_signature_recompute() -> Result<(), BeatMappingError> {
    let mut map = default_map()?;
    let empty_report = map.solve_tempo_map()?;
    assert_eq!(empty_report.anchor_count, 0);
    assert_eq!(empty_report.segment_count, 0);
    assert!(approx_eq(empty_report.average_bpm, 120.0, 1e-6));

    map.register_source_event(SourceEvent::new(
        SourceEventId(1),
        SourceEventKind::AudioTransient,
        0.0,
        1.0,
        "起点".to_string(),
    )?)?;
    map.register_source_event(SourceEvent::new(
        SourceEventId(2),
        SourceEventKind::AudioTransient,
        2.0,
        0.9,
        "第二小节".to_string(),
    )?)?;
    map.bind_anchor(
        AnchorId(1),
        SourceEventId(1),
        MusicalPosition::new(1, 1, 0)?,
        true,
    )?;
    map.bind_anchor(
        AnchorId(2),
        SourceEventId(2),
        MusicalPosition::new(2, 1, 0)?,
        false,
    )?;

    map.set_time_signature(1, TimeSignature::new(3, 4)?)?;
    let report = map.solve_tempo_map()?;
    assert_eq!(report.segment_count, 1);
    assert!(approx_eq(map.segments()[0].bpm, 90.0, 1e-6));
    assert!(map.validate_invariants().is_ok());
    Ok(())
}

#[test]
fn chinese_error_messages_are_non_empty_and_localized() {
    let samples = [
        BeatMappingError::InvalidConfig("测试"),
        BeatMappingError::NonFiniteParameter("测试"),
        BeatMappingError::InvalidTicksPerQuarter(100),
        BeatMappingError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        },
        BeatMappingError::InvalidMusicalPosition,
        BeatMappingError::InvalidBpmBounds,
        BeatMappingError::InvalidEventStrength,
        BeatMappingError::InvalidSmptePosition,
        BeatMappingError::NegativeTime,
        BeatMappingError::ArithmeticOverflow,
        BeatMappingError::DuplicateSourceEvent(SourceEventId(1)),
        BeatMappingError::SourceEventNotFound(SourceEventId(1)),
        BeatMappingError::SourceEventInUse(SourceEventId(1)),
        BeatMappingError::DuplicateAnchor(AnchorId(1)),
        BeatMappingError::AnchorNotFound(AnchorId(1)),
        BeatMappingError::SourceEventAlreadyBound(SourceEventId(1)),
        BeatMappingError::TargetTickAlreadyBound(1),
        BeatMappingError::DuplicateLockedItem(LockedItemId(1)),
        BeatMappingError::LockedItemNotFound(LockedItemId(1)),
        BeatMappingError::AnchorLimitExceeded(10),
        BeatMappingError::NonMonotonicSourceTime,
        BeatMappingError::NonMonotonicTargetPosition,
        BeatMappingError::TimeDeltaTooSmall,
        BeatMappingError::BpmBelowMinimum,
        BeatMappingError::BpmAboveMaximum,
        BeatMappingError::InvariantViolation("测试"),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
