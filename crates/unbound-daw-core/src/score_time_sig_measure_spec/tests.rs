use super::{
    AnacrusisSpec, BeatAccent, BeatGrouping, MeterKind, ScoreMeasurePlan, TimeSigMap,
    TimeSigMeasureError, TimeSignature,
};

#[test]
fn time_signature_validation_and_meter_kind() {
    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(TimeSigMeasureError::InvalidNumerator { numerator: 0 })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(TimeSigMeasureError::InvalidDenominator { denominator: 3 })
    ));

    let s44 = TimeSignature::new(4, 4);
    assert!(s44.is_ok());
    if let Ok(sig) = s44 {
        assert_eq!(sig.meter_kind(), MeterKind::Simple);
        assert_eq!(sig.measure_ticks(480), Ok(1920));
        assert_eq!(sig.unit_ticks(480), Ok(480));
    }

    let s68 = TimeSignature::new(6, 8);
    assert!(s68.is_ok());
    if let Ok(sig) = s68 {
        assert_eq!(sig.meter_kind(), MeterKind::Compound);
        assert_eq!(sig.measure_ticks(480), Ok(1440));
        assert_eq!(sig.unit_ticks(480), Ok(240));
    }

    let s78 = TimeSignature::new(7, 8);
    assert!(s78.is_ok());
    if let Ok(sig) = s78 {
        assert_eq!(sig.meter_kind(), MeterKind::Irregular);
        assert_eq!(sig.measure_ticks(480), Ok(1680));
    }
}

#[test]
fn beat_grouping_compound_and_irregular() {
    let s68 = match TimeSignature::new(6, 8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let g68 = BeatGrouping::default_for(s68);
    assert_eq!(g68.groups(), &[3, 3]);
    assert_eq!(g68.sub_beat_accent(0), BeatAccent::Downbeat);
    assert_eq!(g68.sub_beat_accent(3), BeatAccent::Secondary);
    assert_eq!(g68.sub_beat_accent(2), BeatAccent::Weak);

    let bounds = g68.group_boundaries(s68, 480);
    assert!(bounds.is_ok());
    if let Ok(b) = bounds {
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].start_tick, 0);
        assert_eq!(b[0].duration_ticks, 720);
        assert_eq!(b[0].accent, BeatAccent::Downbeat);
        assert_eq!(b[1].start_tick, 720);
        assert_eq!(b[1].duration_ticks, 720);
        assert_eq!(b[1].accent, BeatAccent::Secondary);
    }

    let s58 = match TimeSignature::new(5, 8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let default_58 = BeatGrouping::default_for(s58);
    assert_eq!(default_58.groups(), &[3, 2]);

    let custom_58 = BeatGrouping::new(s58, vec![2, 3]);
    assert!(custom_58.is_ok());
    assert!(matches!(
        BeatGrouping::new(s58, vec![2, 2]),
        Err(TimeSigMeasureError::BeatGroupingSumMismatch {
            expected: 5,
            actual: 4
        })
    ));
    assert!(matches!(
        BeatGrouping::new(s58, vec![]),
        Err(TimeSigMeasureError::EmptyBeatGrouping)
    ));
}

#[test]
fn mid_score_time_signature_change_plan() {
    let s44 = match TimeSignature::new(4, 4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let s78 = match TimeSignature::new(7, 8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let s34 = match TimeSignature::new(3, 4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut map = match TimeSigMap::new(s44, None) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let g78 = match BeatGrouping::new(s78, vec![3, 2, 2]) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(map.set_change(1, s78, Some(g78)).is_ok());
    assert!(map.set_change(2, s34, None).is_ok());

    let plan = match ScoreMeasurePlan::build(480, &map, None, 3) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(plan.barline_ticks(), vec![0, 1920, 3600, 5040]);
    assert_eq!(plan.display_measure_to_tick(1), Ok(0));
    assert_eq!(plan.display_measure_to_tick(2), Ok(1920));
    assert_eq!(plan.display_measure_to_tick(3), Ok(3600));

    let pos = plan.tick_to_position(1920 + 720);
    assert!(pos.is_ok());
    if let Ok(p) = pos {
        assert_eq!(p.display_measure, 2);
        assert_eq!(p.beat_group_index, 1);
        assert_eq!(p.sub_beat_index, 3);
        assert_eq!(p.tick_in_sub_beat, 0);
        assert_eq!(p.accent, BeatAccent::Secondary);
    }
}

#[test]
fn anacrusis_pickup_and_final_measure_compensation() {
    let s44 = match TimeSignature::new(4, 4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        AnacrusisSpec::new(0, s44, 480, true),
        Err(TimeSigMeasureError::ZeroPickupTicks)
    ));
    assert!(matches!(
        AnacrusisSpec::new(1920, s44, 480, true),
        Err(TimeSigMeasureError::PickupNotShorterThanMeasure {
            pickup_ticks: 1920,
            measure_ticks: 1920
        })
    ));

    let pickup = match AnacrusisSpec::new(480, s44, 480, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let map = match TimeSigMap::new(s44, None) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let plan = match ScoreMeasurePlan::build(480, &map, Some(pickup), 3) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(plan.total_ticks(), 480 + 1920 + 1440);
    assert_eq!(plan.barline_ticks(), vec![0, 480, 2400, 3840]);
    assert_eq!(plan.display_measure_to_tick(0), Ok(0));
    assert_eq!(plan.display_measure_to_tick(1), Ok(480));
    assert_eq!(plan.display_measure_to_tick(2), Ok(2400));

    let first_span = plan.measure_span(0);
    assert!(first_span.is_ok());
    if let Ok(s) = first_span {
        assert!(s.is_anacrusis);
        assert!(!s.is_compensated_final);
        assert_eq!(s.display_number, 0);
    }

    let last_span = plan.measure_span(2);
    assert!(last_span.is_ok());
    if let Ok(s) = last_span {
        assert!(!s.is_anacrusis);
        assert!(s.is_compensated_final);
        assert_eq!(s.duration_ticks, 1440);
    }

    let pickup_pos = plan.tick_to_position(120);
    assert!(pickup_pos.is_ok());
    if let Ok(p) = pickup_pos {
        assert_eq!(p.display_measure, 0);
        assert_eq!(p.sub_beat_index, 3);
        assert_eq!(p.tick_in_sub_beat, 120);
    }

    assert_eq!(plan.check_final_measure_balance(1440), Ok(true));
    assert_eq!(plan.check_final_measure_balance(1920), Ok(false));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = TimeSigMeasureError::InvalidDenominator { denominator: 5 };
    assert!(err.to_string().contains("拍号分母"));
    let overflow = TimeSigMeasureError::ArithmeticOverflow;
    assert!(overflow.to_string().contains("溢出"));
}
