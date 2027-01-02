use super::{
    AnacrusisCoordinateMapper, AnacrusisError, BarNumberingConvention, MeterChangePoint,
    MusicalBarBeatTick, PickupAlignmentMode, PickupBarConfig, TimeSignature,
};

fn base_config(
    numerator: u16,
    denominator: u16,
    pickup_num: u16,
    pickup_den: u16,
    numbering: BarNumberingConvention,
    alignment: PickupAlignmentMode,
) -> PickupBarConfig {
    PickupBarConfig {
        ppq: 480,
        initial_signature: TimeSignature {
            numerator,
            denominator,
        },
        pickup_numerator: pickup_num,
        pickup_denominator: pickup_den,
        pre_roll_bars: 2,
        numbering,
        alignment,
    }
}

#[test]
fn quarter_pickup_origin_alignment_maps_cleanly() -> Result<(), AnacrusisError> {
    let mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        1,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    ))?;
    assert_eq!(mapper.pickup_start_tick()?, 0);
    assert_eq!(mapper.downbeat_tick()?, 480);
    assert_eq!(mapper.bar_start_tick(-1)?, 0);
    assert_eq!(mapper.bar_start_tick(1)?, 480);
    assert_eq!(mapper.bar_start_tick(2)?, 2400);
    assert_eq!(mapper.bar_start_tick(-2)?, -1920);
    assert_eq!(mapper.config().pickup_start_beat()?, 4);

    let pickup_pos = mapper.tick_to_musical(0)?;
    assert_eq!(pickup_pos.bar, -1);
    assert_eq!(pickup_pos.beat, 4);
    assert_eq!(pickup_pos.tick, 0);
    assert!(pickup_pos.is_anacrusis);
    assert!(!pickup_pos.is_pre_roll);
    assert_eq!(pickup_pos.format_label(), "-1.4.000");

    let downbeat_pos = mapper.tick_to_musical(480)?;
    assert_eq!(downbeat_pos.bar, 1);
    assert_eq!(downbeat_pos.beat, 1);
    assert!(!downbeat_pos.is_anacrusis);
    assert!(!downbeat_pos.is_pre_roll);
    Ok(())
}

#[test]
fn right_aligned_downbeat_places_pickup_in_negative_ticks() -> Result<(), AnacrusisError> {
    let mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        3,
        8,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::RightAlignedToDownbeat,
    ))?;
    assert_eq!(mapper.downbeat_tick()?, 0);
    assert_eq!(mapper.pickup_start_tick()?, -720);
    assert_eq!(mapper.pre_roll_start_tick()?, -4560);
    assert_eq!(mapper.beat_offset_from_downbeat(-720)?, -720);
    let pos = mapper.tick_to_musical(-720)?;
    assert_eq!(pos.bar, -1);
    assert_eq!(pos.beat, 3);
    assert_eq!(pos.tick, 240);
    assert!(pos.is_anacrusis);
    let round_trip = mapper.musical_to_tick(pos)?;
    assert_eq!(round_trip, -720);
    Ok(())
}

#[test]
fn include_zero_bar_convention_round_trips_pre_roll_and_pickup() -> Result<(), AnacrusisError> {
    let mapper = AnacrusisCoordinateMapper::new(base_config(
        3,
        4,
        1,
        4,
        BarNumberingConvention::IncludeZeroBar,
        PickupAlignmentMode::RightAlignedToDownbeat,
    ))?;
    assert_eq!(mapper.bar_start_tick(0)?, -480);
    assert_eq!(mapper.bar_start_tick(-1)?, -1920);
    assert_eq!(mapper.bar_start_tick(1)?, 0);
    assert_eq!(mapper.shift_bar_index(-1, 1)?, 0);
    assert_eq!(mapper.shift_bar_index(0, 1)?, 1);

    let tick_zero = mapper.musical_to_tick(MusicalBarBeatTick {
        bar: 0,
        beat: 3,
        tick: 120,
        is_anacrusis: true,
        is_pre_roll: false,
    })?;
    assert_eq!(tick_zero, -360);
    let back = mapper.tick_to_musical(tick_zero)?;
    assert_eq!(back.bar, 0);
    assert_eq!(back.beat, 3);
    assert_eq!(back.tick, 120);
    assert!(back.is_anacrusis);

    let pre = mapper.tick_to_musical(-1000)?;
    assert_eq!(pre.bar, -1);
    assert!(pre.is_pre_roll);
    assert_eq!(mapper.musical_to_tick(pre)?, -1000);
    Ok(())
}

#[test]
fn meter_changes_shift_positive_bar_coordinates_deterministically() -> Result<(), AnacrusisError> {
    let mut mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        2,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    ))?;
    mapper.add_meter_change(MeterChangePoint::new(3, TimeSignature::new(3, 4)?)?)?;
    mapper.add_meter_change(MeterChangePoint::new(5, TimeSignature::new(6, 8)?)?)?;

    assert_eq!(mapper.bar_duration_ticks(-1)?, 960);
    assert_eq!(mapper.bar_duration_ticks(1)?, 1920);
    assert_eq!(mapper.bar_duration_ticks(2)?, 1920);
    assert_eq!(mapper.bar_duration_ticks(3)?, 1440);
    assert_eq!(mapper.bar_duration_ticks(4)?, 1440);
    assert_eq!(mapper.bar_duration_ticks(5)?, 1440);

    assert_eq!(mapper.bar_start_tick(1)?, 960);
    assert_eq!(mapper.bar_start_tick(3)?, 4800);
    assert_eq!(mapper.bar_start_tick(5)?, 7680);

    let pos = MusicalBarBeatTick {
        bar: 5,
        beat: 4,
        tick: 120,
        is_anacrusis: false,
        is_pre_roll: false,
    };
    let tick = mapper.musical_to_tick(pos)?;
    assert_eq!(tick, 7680 + 3 * 240 + 120);
    let back = mapper.tick_to_musical(tick)?;
    assert_eq!(back, pos);
    Ok(())
}

#[test]
fn skip_zero_bar_shift_crosses_origin_without_zero() -> Result<(), AnacrusisError> {
    let mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        1,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    ))?;
    assert_eq!(mapper.shift_bar_index(-1, 1)?, 1);
    assert_eq!(mapper.shift_bar_index(1, -1)?, -1);
    assert_eq!(mapper.shift_bar_index(-2, 3)?, 2);
    assert_eq!(mapper.shift_bar_index(2, -3)?, -2);
    assert_eq!(
        mapper.bar_start_tick(0),
        Err(AnacrusisError::InvalidBarNumberZero)
    );
    Ok(())
}

#[test]
fn build_ruler_marks_and_chinese_labels_cover_pickup_boundary() -> Result<(), AnacrusisError> {
    let mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        2,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    ))?;
    let marks = mapper.build_ruler_marks(-2, 2)?;
    assert_eq!(marks.len(), 4 + 2 + 4 + 4);
    assert_eq!(marks[0].bar, -2);
    assert!(marks[0].is_pre_roll);
    assert_eq!(marks[0].label_zh, "预备 -2");
    assert_eq!(marks[4].bar, -1);
    assert!(marks[4].is_anacrusis);
    assert!(marks[4].is_bar_line);
    assert_eq!(marks[4].label_zh, "弱起 -1");
    assert_eq!(marks[6].bar, 1);
    assert!(marks[6].is_downbeat_origin);
    assert_eq!(marks[6].label_zh, "第 1 小节");

    let summary = mapper.summary()?;
    assert_eq!(summary.pickup_ticks, 960);
    assert_eq!(summary.pre_roll_ticks, 3840);
    assert_eq!(summary.pickup_start_beat, 3);
    assert_eq!(summary.meter_change_count, 1);

    let formatted = mapper.format_timeline_tick_zh(0)?;
    assert_eq!(formatted, "弱起 -1 第 3 拍 +0 刻度");
    Ok(())
}

#[test]
fn validation_rejects_invalid_configurations_with_chinese_errors() -> Result<(), AnacrusisError> {
    let full_pickup = base_config(
        4,
        4,
        4,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    );
    let err = AnacrusisCoordinateMapper::new(full_pickup);
    assert!(matches!(
        err,
        Err(AnacrusisError::InvalidPickupDuration { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("弱起小节长度无效"));
    }

    let before_one = MeterChangePoint::new(0, TimeSignature::new(3, 4)?);
    assert!(matches!(
        before_one,
        Err(AnacrusisError::MeterChangeBeforeMeasureOne(0))
    ));
    if let Err(e) = before_one {
        assert!(e.to_string().contains("拍号变更不得早于第 1 小节"));
    }

    let bad_den = TimeSignature::new(3, 6);
    assert!(matches!(
        bad_den,
        Err(AnacrusisError::InvalidTimeSignature { .. })
    ));

    let mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        1,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    ))?;
    let early_beat = mapper.musical_to_tick(MusicalBarBeatTick {
        bar: -1,
        beat: 2,
        tick: 0,
        is_anacrusis: true,
        is_pre_roll: false,
    });
    assert!(matches!(
        early_beat,
        Err(AnacrusisError::PickupBeatBeforeStart { .. })
    ));
    Ok(())
}

#[test]
fn duplicate_meter_change_and_zero_ppq_are_rejected() -> Result<(), AnacrusisError> {
    let mut cfg = base_config(
        4,
        4,
        1,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    );
    cfg.ppq = 0;
    assert_eq!(
        AnacrusisCoordinateMapper::new(cfg),
        Err(AnacrusisError::InvalidPpq(0))
    );

    let mut mapper = AnacrusisCoordinateMapper::new(base_config(
        4,
        4,
        1,
        4,
        BarNumberingConvention::SkipZeroNegativeBars,
        PickupAlignmentMode::OriginAtPickupStart,
    ))?;
    let dup = mapper.add_meter_change(MeterChangePoint::new(1, TimeSignature::new(3, 4)?)?);
    assert_eq!(dup, Err(AnacrusisError::DuplicateMeterChange(1)));
    Ok(())
}
