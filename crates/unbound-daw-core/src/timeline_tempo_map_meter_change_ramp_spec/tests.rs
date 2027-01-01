use super::{
    BarBeatPosition, BeatCountingMode, MeterNode, MeterSignature, SampleRoundingMode, SmfTempoMeta,
    StandardSampleRate, TempoMap, TempoMapError, TempoNode, TempoTransitionCurve, TimebaseLockMode,
    TimelineEventAnchor, default_ppqn, max_bpm_limit, min_bpm_limit,
};

fn assert_close(actual: f64, expected: f64, tol: f64) -> Result<(), String> {
    if (actual - expected).abs() <= tol {
        Ok(())
    } else {
        Err(format!(
            "数值偏差超限：实际={:.12}，期望={:.12}，允许误差={:.12}",
            actual, expected, tol
        ))
    }
}

fn require_ok<T>(res: Result<T, TempoMapError>) -> Result<T, String> {
    res.map_err(|err| format!("预期成功却返回错误：{}", err))
}

fn require_err<T>(res: Result<T, TempoMapError>) -> Result<TempoMapError, String> {
    match res {
        Ok(_) => Err("预期返回错误却成功".to_string()),
        Err(err) => Ok(err),
    }
}

#[test]
fn validation_rejects_invalid_params_and_duplicates() -> Result<(), String> {
    assert_close(min_bpm_limit(), 1.0, 1e-12)?;
    assert_close(max_bpm_limit(), 999.0, 1e-12)?;
    assert_eq!(default_ppqn(), 960);

    let err_ppqn = require_err(TempoMap::constant(0, 120.0, 4, 4))?;
    assert!(matches!(err_ppqn, TempoMapError::InvalidPpqn { ppqn: 0 }));
    assert!(err_ppqn.to_string().contains("刻度数无效"));

    let err_bpm_low = require_err(TempoNode::new(0, 0.5, TempoTransitionCurve::Step))?;
    assert!(matches!(err_bpm_low, TempoMapError::InvalidBpm { .. }));

    let err_bpm_nan = require_err(TempoNode::new(0, f64::NAN, TempoTransitionCurve::Step))?;
    assert!(matches!(err_bpm_nan, TempoMapError::InvalidBpm { .. }));

    let err_exp = require_err(TempoNode::new(
        0,
        120.0,
        TempoTransitionCurve::Power { exponent: 0.0 },
    ))?;
    assert!(matches!(
        err_exp,
        TempoMapError::InvalidCurveExponent { .. }
    ));

    let err_non_pow2 = require_err(MeterSignature::new(3, 6))?;
    assert!(matches!(
        err_non_pow2,
        TempoMapError::InvalidMeterDenominator { denominator: 6 }
    ));
    assert!(err_non_pow2.to_string().contains("2 的幂次"));

    let err_num = require_err(MeterSignature::new(0, 4))?;
    assert!(matches!(
        err_num,
        TempoMapError::InvalidMeterNumerator { numerator: 0 }
    ));

    let n0 = require_ok(TempoNode::new(0, 120.0, TempoTransitionCurve::Step))?;
    let n1 = require_ok(TempoNode::new(0, 130.0, TempoTransitionCurve::Step))?;
    let m0 = require_ok(MeterNode::new(0, 4, 4))?;
    let err_dup_tempo = require_err(TempoMap::new(960, vec![n0, n1], vec![m0], None))?;
    assert!(matches!(
        err_dup_tempo,
        TempoMapError::DuplicateTempoNode { tick: 0 }
    ));

    let m1 = require_ok(MeterNode::new(0, 3, 4))?;
    let err_dup_meter = require_err(TempoMap::new(960, vec![n0], vec![m0, m1], None))?;
    assert!(matches!(
        err_dup_meter,
        TempoMapError::DuplicateMeterNode { tick: 0 }
    ));

    let n_nonzero = require_ok(TempoNode::new(480, 120.0, TempoTransitionCurve::Step))?;
    let err_missing_t0 = require_err(TempoMap::new(960, vec![n_nonzero], vec![m0], None))?;
    assert!(matches!(
        err_missing_t0,
        TempoMapError::MissingInitialTempoNode
    ));

    let m_nonzero = require_ok(MeterNode::new(480, 4, 4))?;
    let err_missing_m0 = require_err(TempoMap::new(960, vec![n0], vec![m_nonzero], None))?;
    assert!(matches!(
        err_missing_m0,
        TempoMapError::MissingInitialMeterNode
    ));

    let err_incompat = require_err(TempoMap::constant(1, 120.0, 4, 8))?;
    assert!(matches!(
        err_incompat,
        TempoMapError::IncompatiblePpqnForMeter {
            ppqn: 1,
            denominator: 8
        }
    ));

    let err_pickup = require_err(TempoMap::new(960, vec![n0], vec![m0], Some(3840)))?;
    assert!(matches!(
        err_pickup,
        TempoMapError::InvalidPickupLength {
            pickup_ticks: 3840,
            first_bar_ticks: 3840
        }
    ));

    Ok(())
}

#[test]
fn step_tempo_map_bidirectional_tick_seconds_and_samples() -> Result<(), String> {
    let n0 = require_ok(TempoNode::new(0, 120.0, TempoTransitionCurve::Step))?;
    let n1 = require_ok(TempoNode::new(960 * 4, 60.0, TempoTransitionCurve::Step))?;
    let m0 = require_ok(MeterNode::new(0, 4, 4))?;
    let map = require_ok(TempoMap::new(960, vec![n0, n1], vec![m0], None))?;

    assert_eq!(map.ppqn(), 960);
    assert_eq!(map.pickup_ticks(), None);
    assert_eq!(map.tempo_nodes().len(), 2);
    assert_eq!(map.meter_nodes().len(), 1);
    assert!(map.tempo_change_ticks().contains(&3840));
    assert!(map.meter_change_ticks().contains(&0));

    assert_close(require_ok(map.tick_to_seconds(0.0))?, 0.0, 1e-12)?;
    assert_close(require_ok(map.tick_to_seconds(3840.0))?, 2.0, 1e-12)?;
    assert_close(require_ok(map.tick_to_seconds(7680.0))?, 6.0, 1e-12)?;

    assert_close(require_ok(map.seconds_to_tick(0.0))?, 0.0, 1e-12)?;
    assert_close(require_ok(map.seconds_to_tick(2.0))?, 3840.0, 1e-9)?;
    assert_close(require_ok(map.seconds_to_tick(6.0))?, 7680.0, 1e-9)?;

    assert_close(require_ok(map.bpm_at_tick(1000.0))?, 120.0, 1e-12)?;
    assert_close(require_ok(map.bpm_at_tick(5000.0))?, 60.0, 1e-12)?;
    assert_close(require_ok(map.bpm_at_seconds(3.5))?, 60.0, 1e-12)?;

    for rate in [
        StandardSampleRate::Hz44100,
        StandardSampleRate::Hz48000,
        StandardSampleRate::Hz96000,
        StandardSampleRate::Hz192000,
    ] {
        let parsed = require_ok(StandardSampleRate::from_hz(rate.as_hz()))?;
        assert_eq!(parsed, rate);

        let samples =
            require_ok(map.tick_to_samples_standard(3840.0, rate, SampleRoundingMode::Round))?;
        assert_eq!(samples, u64::from(rate.as_hz()) * 2);

        let tick_back = require_ok(map.samples_to_tick_standard(samples, rate))?;
        assert_close(tick_back, 3840.0, 1e-6)?;
    }

    let s_floor = require_ok(map.seconds_to_samples(
        1.0 / 48_000.0 * 10.7,
        48_000,
        SampleRoundingMode::Floor,
    ))?;
    let s_ceil = require_ok(map.seconds_to_samples(
        1.0 / 48_000.0 * 10.2,
        48_000,
        SampleRoundingMode::Ceil,
    ))?;
    assert_eq!(s_floor, 10);
    assert_eq!(s_ceil, 11);

    let err_rate = require_err(StandardSampleRate::from_hz(22_050))?;
    assert!(matches!(
        err_rate,
        TempoMapError::InvalidSampleRate {
            sample_rate_hz: 22_050
        }
    ));

    let err_neg = require_err(map.seconds_to_tick(-0.1))?;
    assert!(matches!(
        err_neg,
        TempoMapError::NegativeOrNonFiniteTime { .. }
    ));

    let err_tick = require_err(map.tick_to_seconds(-1.0))?;
    assert!(matches!(err_tick, TempoMapError::InvalidTickValue { .. }));

    Ok(())
}

#[test]
fn linear_exponential_and_power_ramps_closed_form_and_inversion() -> Result<(), String> {
    let n0 = require_ok(TempoNode::new(0, 60.0, TempoTransitionCurve::Linear))?;
    let n1 = require_ok(TempoNode::new(
        960 * 4,
        120.0,
        TempoTransitionCurve::Exponential,
    ))?;
    let n2 = require_ok(TempoNode::new(
        960 * 8,
        180.0,
        TempoTransitionCurve::Power { exponent: 2.0 },
    ))?;
    let n3 = require_ok(TempoNode::new(960 * 12, 90.0, TempoTransitionCurve::Step))?;
    let m0 = require_ok(MeterNode::new(0, 4, 4))?;
    let map = require_ok(TempoMap::new(960, vec![n0, n1, n2, n3], vec![m0], None))?;

    let expected_linear_dur = (60.0 * 4.0) * (120.0_f64 / 60.0_f64).ln() / (120.0 - 60.0);
    let t1 = require_ok(map.tick_to_seconds(3840.0))?;
    assert_close(t1, expected_linear_dur, 1e-12)?;

    let k = (180.0_f64 / 120.0_f64).ln();
    let expected_exp_dur = (60.0 * 4.0) * (1.0 - (-k).exp()) / (120.0 * k);
    let t2 = require_ok(map.tick_to_seconds(7680.0))?;
    assert_close(t2, expected_linear_dur + expected_exp_dur, 1e-12)?;

    assert_close(require_ok(map.bpm_at_tick(1920.0))?, 90.0, 1e-12)?;
    assert_close(
        require_ok(map.bpm_at_tick(5760.0))?,
        (120.0_f64 * 180.0_f64).sqrt(),
        1e-11,
    )?;
    assert_close(
        require_ok(map.bpm_at_tick(9600.0))?,
        180.0 + (90.0 - 180.0) * 0.25,
        1e-12,
    )?;

    let test_ticks = [
        0.0, 321.5, 1920.0, 3840.0, 4912.25, 7680.0, 8888.75, 10500.0, 11520.0, 14000.0,
    ];
    for &tick in &test_ticks {
        let sec = require_ok(map.tick_to_seconds(tick))?;
        let recovered = require_ok(map.seconds_to_tick(sec))?;
        assert_close(recovered, tick, 1e-6)?;
    }

    let power_linear_node0 = require_ok(TempoNode::new(
        0,
        80.0,
        TempoTransitionCurve::Power { exponent: 1.0 },
    ))?;
    let power_linear_node1 = require_ok(TempoNode::new(3840, 160.0, TempoTransitionCurve::Step))?;
    let linear_ref0 = require_ok(TempoNode::new(0, 80.0, TempoTransitionCurve::Linear))?;
    let map_pow1 = require_ok(TempoMap::new(
        960,
        vec![power_linear_node0, power_linear_node1],
        vec![m0],
        None,
    ))?;
    let map_lin = require_ok(TempoMap::new(
        960,
        vec![linear_ref0, power_linear_node1],
        vec![m0],
        None,
    ))?;
    assert_close(
        require_ok(map_pow1.tick_to_seconds(2400.0))?,
        require_ok(map_lin.tick_to_seconds(2400.0))?,
        1e-12,
    )?;

    Ok(())
}

#[test]
fn meter_changes_compound_meters_and_pickup_bar_roundtrip() -> Result<(), String> {
    let t0 = require_ok(TempoNode::new(0, 120.0, TempoTransitionCurve::Step))?;
    let m0 = require_ok(MeterNode::new(0, 4, 4))?;
    let m1 = require_ok(MeterNode::new(960 + 3840 * 2, 6, 8))?;
    let m2 = require_ok(MeterNode::new(960 + 3840 * 2 + 2880 * 2, 5, 4))?;

    let map = require_ok(TempoMap::new(960, vec![t0], vec![m0, m1, m2], Some(960)))?;
    assert_eq!(map.pickup_ticks(), Some(960));

    let pickup_pos = require_ok(map.tick_to_bar_beat(480, BeatCountingMode::DenominatorUnit))?;
    assert_eq!(
        pickup_pos,
        BarBeatPosition {
            bar: 0,
            beat: 1,
            sub_tick: 480,
            is_pickup: true,
        }
    );
    assert_eq!(
        require_ok(map.bar_beat_to_tick(pickup_pos, BeatCountingMode::DenominatorUnit))?,
        480
    );

    let bar1_start = require_ok(map.tick_to_bar_beat(960, BeatCountingMode::DenominatorUnit))?;
    assert_eq!(
        bar1_start,
        BarBeatPosition {
            bar: 1,
            beat: 1,
            sub_tick: 0,
            is_pickup: false,
        }
    );

    let compound_tick = 960 + 3840 * 2 + 1440 + 120;
    let sig_at_compound = map.meter_at_tick(compound_tick);
    assert!(sig_at_compound.is_compound());

    let pos_denom =
        require_ok(map.tick_to_bar_beat(compound_tick, BeatCountingMode::DenominatorUnit))?;
    assert_eq!(
        pos_denom,
        BarBeatPosition {
            bar: 3,
            beat: 4,
            sub_tick: 120,
            is_pickup: false,
        }
    );
    assert_eq!(
        require_ok(map.bar_beat_to_tick(pos_denom, BeatCountingMode::DenominatorUnit))?,
        compound_tick
    );

    let pos_dotted =
        require_ok(map.tick_to_bar_beat(compound_tick, BeatCountingMode::CompoundDotted))?;
    assert_eq!(
        pos_dotted,
        BarBeatPosition {
            bar: 3,
            beat: 2,
            sub_tick: 120,
            is_pickup: false,
        }
    );
    assert_eq!(
        require_ok(map.bar_beat_to_tick(pos_dotted, BeatCountingMode::CompoundDotted))?,
        compound_tick
    );

    let five_four_tick = 960 + 3840 * 2 + 2880 * 2 + 960 * 4 + 240;
    let pos_54 =
        require_ok(map.tick_to_bar_beat(five_four_tick, BeatCountingMode::DenominatorUnit))?;
    assert_eq!(
        pos_54,
        BarBeatPosition {
            bar: 5,
            beat: 5,
            sub_tick: 240,
            is_pickup: false,
        }
    );
    assert_eq!(
        require_ok(map.bar_beat_to_tick(pos_54, BeatCountingMode::DenominatorUnit))?,
        five_four_tick
    );

    let err_oob_beat = require_err(map.bar_beat_to_tick(
        BarBeatPosition {
            bar: 3,
            beat: 3,
            sub_tick: 0,
            is_pickup: false,
        },
        BeatCountingMode::CompoundDotted,
    ))?;
    assert!(matches!(
        err_oob_beat,
        TempoMapError::InvalidBarBeatPosition { .. }
    ));

    Ok(())
}

#[test]
fn smf_tempo_meta_three_byte_codec_roundtrip() -> Result<(), String> {
    let meta_120 = require_ok(SmfTempoMeta::from_bpm(120.0))?;
    assert_eq!(meta_120.microseconds_per_quarter, 500_000);
    assert_eq!(meta_120.encode_payload(), [0x07, 0xA1, 0x20]);
    assert_eq!(
        meta_120.encode_meta_event(),
        [0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]
    );

    let decoded = require_ok(SmfTempoMeta::decode_meta_event(&[
        0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20,
    ]))?;
    assert_eq!(decoded, meta_120);
    assert_close(decoded.to_bpm(), 120.0, 1e-12)?;

    let err_zero = require_err(SmfTempoMeta::decode_payload([0, 0, 0]))?;
    assert!(matches!(
        err_zero,
        TempoMapError::InvalidSmfTempoValue {
            microseconds_per_quarter: 0
        }
    ));

    let err_hdr = require_err(SmfTempoMeta::decode_meta_event(&[0xFF, 0x51, 0x02, 0x00]))?;
    assert!(matches!(
        err_hdr,
        TempoMapError::InvalidSmfMetaHeader { length: 4 }
    ));

    Ok(())
}

#[test]
fn tempo_scaling_and_timebase_lock_event_remapping() -> Result<(), String> {
    let n0 = require_ok(TempoNode::new(0, 120.0, TempoTransitionCurve::Step))?;
    let n1 = require_ok(TempoNode::new(3840, 100.0, TempoTransitionCurve::Linear))?;
    let n2 = require_ok(TempoNode::new(7680, 140.0, TempoTransitionCurve::Step))?;
    let m0 = require_ok(MeterNode::new(0, 4, 4))?;
    let base = require_ok(TempoMap::new(960, vec![n0, n1, n2], vec![m0], None))?;

    let doubled = require_ok(base.scale_all_tempo_by_factor(2.0))?;
    let base_end_sec = require_ok(base.tick_to_seconds(7680.0))?;
    let doubled_end_sec = require_ok(doubled.tick_to_seconds(7680.0))?;
    assert_close(doubled_end_sec, base_end_sec * 0.5, 1e-11)?;

    let local_scaled = require_ok(base.scale_range_tempo_by_factor(1920, 5760, 0.5))?;
    assert_close(require_ok(local_scaled.bpm_at_tick(960.0))?, 120.0, 1e-12)?;
    assert_close(require_ok(local_scaled.bpm_at_tick(1920.0))?, 60.0, 1e-12)?;
    assert_close(require_ok(local_scaled.bpm_at_tick(3840.0))?, 50.0, 1e-12)?;
    assert_close(require_ok(local_scaled.bpm_at_tick(7680.0))?, 140.0, 1e-12)?;

    let events = vec![
        TimelineEventAnchor {
            id: 1,
            tick: 960.0,
            duration_ticks: 960.0,
        },
        TimelineEventAnchor {
            id: 2,
            tick: 4800.0,
            duration_ticks: 1920.0,
        },
    ];

    let locked_beats =
        require_ok(base.remap_events(&doubled, &events, TimebaseLockMode::LockMusicalTicks))?;
    assert_eq!(locked_beats.len(), 2);
    assert_close(locked_beats[0].new_tick, 960.0, 1e-12)?;
    assert_close(locked_beats[0].new_duration_ticks, 960.0, 1e-12)?;
    assert_close(
        locked_beats[0].new_seconds,
        locked_beats[0].old_seconds * 0.5,
        1e-11,
    )?;
    assert_close(
        locked_beats[1].new_duration_seconds,
        locked_beats[1].old_duration_seconds * 0.5,
        1e-11,
    )?;

    let locked_time =
        require_ok(base.remap_events(&doubled, &events, TimebaseLockMode::LockPhysicalSeconds))?;
    assert_close(
        locked_time[0].new_seconds,
        locked_time[0].old_seconds,
        1e-12,
    )?;
    assert_close(
        locked_time[0].new_duration_seconds,
        locked_time[0].old_duration_seconds,
        1e-12,
    )?;
    assert_close(locked_time[0].new_tick, 1920.0, 1e-6)?;
    assert_close(locked_time[0].new_duration_ticks, 1920.0, 1e-6)?;

    let err_range = require_err(base.scale_range_tempo_by_factor(3840, 3840, 1.2))?;
    assert!(matches!(
        err_range,
        TempoMapError::InvalidTimeRange {
            start_tick: 3840,
            end_tick: 3840
        }
    ));

    let err_factor = require_err(base.scale_all_tempo_by_factor(0.0))?;
    assert!(matches!(
        err_factor,
        TempoMapError::InvalidScaleFactor { .. }
    ));

    Ok(())
}
