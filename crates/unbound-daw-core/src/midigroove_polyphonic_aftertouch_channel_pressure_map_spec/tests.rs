use super::{
    AftertouchCurveConfig, AftertouchError, AftertouchMapper, AggregationStrategy,
    ChannelPressureEvent, PolyAftertouchEvent, SparseThrottleFilter, apply_deadzone_and_curve,
    denormalize_pressure, normalize_pressure,
};
use std::collections::BTreeSet;

fn assert_ok<T, E: std::fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期成功但返回错误: {:?}", err);
            loop {}
        }
    }
}

#[test]
fn midi_bytes_round_trip_poly_and_channel() {
    let poly = assert_ok(PolyAftertouchEvent::new(3, 60, 95, 10.0));
    let raw_poly = assert_ok(poly.to_midi_bytes());
    assert_eq!(raw_poly, [0xA3, 60, 95]);
    let decoded_poly = assert_ok(PolyAftertouchEvent::from_midi_bytes(raw_poly, 10.0));
    assert_eq!(decoded_poly, poly);

    let ch = assert_ok(ChannelPressureEvent::new(5, 80, 20.0));
    let raw_ch = assert_ok(ch.to_midi_bytes());
    assert_eq!(raw_ch, [0xD5, 80]);
    let decoded_ch = assert_ok(ChannelPressureEvent::from_midi_bytes(raw_ch, 20.0));
    assert_eq!(decoded_ch, ch);
}

#[test]
fn validation_errors_use_chinese_messages() {
    let err_ch = PolyAftertouchEvent::new(16, 60, 50, 0.0);
    assert_eq!(err_ch, Err(AftertouchError::InvalidChannel(16)));
    if let Err(e) = err_ch {
        assert!(e.to_string().contains("通道"));
    }

    let err_note = PolyAftertouchEvent::new(0, 128, 50, 0.0);
    assert_eq!(err_note, Err(AftertouchError::InvalidNote(128)));

    let err_status = ChannelPressureEvent::from_midi_bytes([0xB0, 10], 0.0);
    assert_eq!(err_status, Err(AftertouchError::InvalidStatusByte(0xB0)));

    let err_dz = AftertouchCurveConfig::new(127, 1.0, 0.0, true);
    assert_eq!(err_dz, Err(AftertouchError::InvalidDeadzone(127)));

    let err_exp = AftertouchCurveConfig::new(0, 0.0, 0.0, true);
    assert_eq!(err_exp, Err(AftertouchError::InvalidExponent));

    let err_interval = AftertouchCurveConfig::new(0, 1.0, -1.0, true);
    assert_eq!(err_interval, Err(AftertouchError::InvalidMinInterval));
}

#[test]
fn aggregation_strategies_max_average_last_highest() {
    let cfg = AftertouchCurveConfig::default_linear();

    let mut max_mapper = assert_ok(AftertouchMapper::new(AggregationStrategy::Max, cfg));
    assert_ok(
        max_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 60, 40, 1.0))),
    );
    let out = assert_ok(
        max_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 64, 90, 2.0))),
    );
    assert_eq!(out, Some(assert_ok(ChannelPressureEvent::new(0, 90, 2.0))));
    let out2 = assert_ok(
        max_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 67, 50, 3.0))),
    );
    assert_eq!(out2, Some(assert_ok(ChannelPressureEvent::new(0, 90, 3.0))));

    let mut avg_mapper = assert_ok(AftertouchMapper::new(AggregationStrategy::Average, cfg));
    assert_ok(
        avg_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 60, 30, 1.0))),
    );
    assert_ok(
        avg_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 64, 60, 2.0))),
    );
    let out_avg = assert_ok(
        avg_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 67, 90, 3.0))),
    );
    assert_eq!(
        out_avg,
        Some(assert_ok(ChannelPressureEvent::new(0, 60, 3.0)))
    );

    let mut last_mapper = assert_ok(AftertouchMapper::new(
        AggregationStrategy::LastActiveNote,
        cfg,
    ));
    assert_ok(
        last_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 72, 110, 1.0))),
    );
    let out_last = assert_ok(
        last_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 55, 25, 2.0))),
    );
    assert_eq!(
        out_last,
        Some(assert_ok(ChannelPressureEvent::new(0, 25, 2.0)))
    );

    let mut high_mapper = assert_ok(AftertouchMapper::new(
        AggregationStrategy::HighestPitch,
        cfg,
    ));
    assert_ok(
        high_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 72, 110, 1.0))),
    );
    let out_high = assert_ok(
        high_mapper.process_poly_to_channel(assert_ok(PolyAftertouchEvent::new(0, 55, 25, 2.0))),
    );
    assert_eq!(
        out_high,
        Some(assert_ok(ChannelPressureEvent::new(0, 110, 2.0)))
    );
}

#[test]
fn channel_pressure_fans_out_to_active_note_set() {
    let cfg = AftertouchCurveConfig::default_linear();
    let mut mapper = assert_ok(AftertouchMapper::new(AggregationStrategy::Max, cfg));
    assert_ok(mapper.note_on(2, 67, 0, 1.0));
    assert_ok(mapper.note_on(2, 60, 0, 2.0));
    assert_ok(mapper.note_on(2, 64, 0, 3.0));

    let mut target_set = BTreeSet::new();
    target_set.insert(60);
    target_set.insert(64);
    target_set.insert(67);
    assert_eq!(assert_ok(mapper.active_note_set(2)), target_set);

    let fanout = assert_ok(
        mapper.process_channel_to_poly(assert_ok(ChannelPressureEvent::new(2, 77, 10.0))),
    );
    assert_eq!(fanout.len(), 3);
    assert_eq!(fanout[0].note, 60);
    assert_eq!(fanout[1].note, 64);
    assert_eq!(fanout[2].note, 67);
    for ev in &fanout {
        assert_eq!(ev.channel, 2);
        assert_eq!(ev.pressure, 77);
        assert_eq!(ev.timestamp_ms, 10.0);
    }

    let empty = assert_ok(
        mapper.process_channel_to_poly(assert_ok(ChannelPressureEvent::new(4, 100, 12.0))),
    );
    assert!(empty.is_empty());
}

#[test]
fn deadzone_and_power_curve_shaping() {
    let cfg = assert_ok(AftertouchCurveConfig::new(27, 2.0, 0.0, true));
    assert_eq!(assert_ok(apply_deadzone_and_curve(0, cfg)), 0);
    assert_eq!(assert_ok(apply_deadzone_and_curve(27, cfg)), 0);
    assert_eq!(assert_ok(apply_deadzone_and_curve(127, cfg)), 127);

    let mid = assert_ok(apply_deadzone_and_curve(77, cfg));
    assert_eq!(mid, 32);

    let norm = assert_ok(normalize_pressure(127));
    assert!((norm - 1.0).abs() < 1e-12);
    assert_eq!(assert_ok(denormalize_pressure(norm)), 127);
}

#[test]
fn sparse_throttle_filter_and_zero_bypass() {
    let mut filter = assert_ok(SparseThrottleFilter::new(10.0, true));
    assert!(assert_ok(filter.should_emit(0, None, 50, 0.0)));
    assert!(!assert_ok(filter.should_emit(0, None, 60, 5.0)));
    assert!(assert_ok(filter.should_emit(0, None, 70, 10.0)));
    assert!(assert_ok(filter.should_emit(0, None, 0, 12.0)));
    assert!(!assert_ok(filter.should_emit(0, None, 0, 15.0)));
    assert_eq!(
        filter.should_emit(0, None, 10, 11.0),
        Err(AftertouchError::NonMonotonicTimestamp)
    );
}

#[test]
fn note_off_updates_fallback_and_resets_correctly() {
    let cfg = AftertouchCurveConfig::default_linear();
    let mut mapper = assert_ok(AftertouchMapper::new(
        AggregationStrategy::LastActiveNote,
        cfg,
    ));
    assert_ok(mapper.note_on(1, 60, 45, 1.0));
    assert_ok(mapper.note_on(1, 64, 88, 2.0));
    assert_eq!(assert_ok(mapper.aggregate_channel(1)), 88);

    let released = assert_ok(mapper.note_off(1, 64, 3.0));
    assert_eq!(
        released,
        Some(assert_ok(ChannelPressureEvent::new(1, 45, 3.0)))
    );

    let released_last = assert_ok(mapper.note_off(1, 60, 4.0));
    assert_eq!(
        released_last,
        Some(assert_ok(ChannelPressureEvent::new(1, 0, 4.0)))
    );

    assert_ok(mapper.reset_channel(1));
    assert!(assert_ok(mapper.active_note_set(1)).is_empty());
    mapper.reset_all();
}
