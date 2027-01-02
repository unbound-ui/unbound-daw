use super::{BarBeatTick, RampShape, TempoPoint, TempoRampError, TempoRampTimeline, TimeSignature};
use std::collections::BTreeMap;

fn default_meter_map() -> BTreeMap<u64, TimeSignature> {
    let mut meters = BTreeMap::new();
    meters.insert(
        1,
        TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    );
    meters
}

fn make_meter(numerator: u16, denominator: u16) -> Result<TimeSignature, TempoRampError> {
    TimeSignature::new(numerator, denominator)
}

fn approx_eq(lhs: f64, rhs: f64, tol: f64) -> bool {
    (lhs - rhs).abs() <= tol
}

#[test]
fn linear_ramp_exact_logarithmic_integral_and_inverse() {
    let meters = default_meter_map();
    let p0 = match TempoPoint::new(0.0, 60.0, RampShape::LinearBeat) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建起点失败：{e}");
            return;
        }
    };
    let p1 = match TempoPoint::new(4.0, 120.0, RampShape::Step) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建终点失败：{e}");
            return;
        }
    };
    let timeline = match TempoRampTimeline::new(960, &[p0, p1], &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };

    let target_end = 4.0 * 2.0_f64.ln();
    let actual_end = match timeline.beat_to_seconds(4.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "拍转秒失败：{e}");
            return;
        }
    };
    assert!(approx_eq(actual_end, target_end, 1e-9));

    for sample_beat in [0.0, 0.5, 1.0, 2.0, 3.25, 4.0, 6.5, 10.0] {
        let sec = match timeline.beat_to_seconds(sample_beat) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "采样拍转秒失败：{e}");
                return;
            }
        };
        let back = match timeline.seconds_to_beat(sec) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "采样秒转拍失败：{e}");
                return;
            }
        };
        assert!(approx_eq(back, sample_beat, 1e-8));
    }

    let mid_bpm = match timeline.bpm_at_beat(2.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "中点速度计算失败：{e}");
            return;
        }
    };
    assert!(approx_eq(mid_bpm, 90.0, 1e-9));

    let mid_sec = match timeline.beat_to_seconds(2.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "中点时间计算失败：{e}");
            return;
        }
    };
    let mid_bpm_from_sec = match timeline.bpm_at_seconds(mid_sec) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "由时间反查速度失败：{e}");
            return;
        }
    };
    assert!(approx_eq(mid_bpm_from_sec, 90.0, 1e-8));
}

#[test]
fn decelerating_ramp_and_step_segment_combination() {
    let meters = default_meter_map();
    let points = match (
        TempoPoint::new(0.0, 120.0, RampShape::Step),
        TempoPoint::new(4.0, 180.0, RampShape::LinearBeat),
        TempoPoint::new(12.0, 90.0, RampShape::Step),
    ) {
        (Ok(a), Ok(b), Ok(c)) => vec![a, b, c],
        _ => {
            assert!(false, "构建速度锚点失败");
            return;
        }
    };
    let timeline = match TempoRampTimeline::new(960, &points, &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };

    let t_at_4 = match timeline.beat_to_seconds(4.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "第 4 拍换算失败：{e}");
            return;
        }
    };
    assert!(approx_eq(t_at_4, 2.0, 1e-9));

    let slope = (90.0 - 180.0) / 8.0;
    let ramp_dur = (60.0 / slope) * (90.0_f64 / 180.0_f64).ln();
    let t_at_12 = match timeline.beat_to_seconds(12.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "第 12 拍换算失败：{e}");
            return;
        }
    };
    assert!(approx_eq(t_at_12, 2.0 + ramp_dur, 1e-9));

    let back = match timeline.seconds_to_beat(t_at_12) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "反演第 12 拍失败：{e}");
            return;
        }
    };
    assert!(approx_eq(back, 12.0, 1e-8));
}

#[test]
fn flat_linear_ramp_matches_constant_tempo_formula() {
    let meters = default_meter_map();
    let points = match (
        TempoPoint::new(0.0, 120.0, RampShape::LinearBeat),
        TempoPoint::new(8.0, 120.0, RampShape::Step),
    ) {
        (Ok(a), Ok(b)) => vec![a, b],
        _ => {
            assert!(false, "构建等速线性锚点失败");
            return;
        }
    };
    let timeline = match TempoRampTimeline::new(960, &points, &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };
    let sec = match timeline.beat_to_seconds(8.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "换算失败：{e}");
            return;
        }
    };
    assert!(approx_eq(sec, 4.0, 1e-9));
    let beat = match timeline.seconds_to_beat(2.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "反演失败：{e}");
            return;
        }
    };
    assert!(approx_eq(beat, 5.0, 1e-9));
}

#[test]
fn leading_offset_creates_initial_step_segment() {
    let meters = default_meter_map();
    let p0 = match TempoPoint::new(4.0, 120.0, RampShape::LinearBeat) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建锚点失败：{e}");
            return;
        }
    };
    let p1 = match TempoPoint::new(8.0, 150.0, RampShape::Step) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建终点失败：{e}");
            return;
        }
    };
    let timeline = match TempoRampTimeline::new(960, &[p0, p1], &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };
    let t2 = match timeline.beat_to_seconds(2.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "前导段换算失败：{e}");
            return;
        }
    };
    assert!(approx_eq(t2, 1.0, 1e-9));
    assert_eq!(timeline.segments().len(), 2);
}

#[test]
fn time_signature_changes_round_trip_with_bbt_and_seconds() {
    let mut meters = BTreeMap::new();
    let s44 = match make_meter(4, 4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建 4/4 失败：{e}");
            return;
        }
    };
    let s34 = match make_meter(3, 4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建 3/4 失败：{e}");
            return;
        }
    };
    let s68 = match make_meter(6, 8) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建 6/8 失败：{e}");
            return;
        }
    };
    meters.insert(1, s44);
    meters.insert(3, s34);
    meters.insert(5, s68);

    let p0 = match TempoPoint::new(0.0, 100.0, RampShape::LinearBeat) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建起点失败：{e}");
            return;
        }
    };
    let p1 = match TempoPoint::new(16.0, 140.0, RampShape::Step) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建终点失败：{e}");
            return;
        }
    };
    let timeline = match TempoRampTimeline::new(960, &[p0, p1], &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };

    let cases = [
        (
            BarBeatTick {
                bar: 1,
                beat: 1,
                tick: 0,
            },
            0.0,
        ),
        (
            BarBeatTick {
                bar: 2,
                beat: 3,
                tick: 480,
            },
            6.5,
        ),
        (
            BarBeatTick {
                bar: 3,
                beat: 1,
                tick: 0,
            },
            8.0,
        ),
        (
            BarBeatTick {
                bar: 4,
                beat: 2,
                tick: 240,
            },
            12.25,
        ),
        (
            BarBeatTick {
                bar: 5,
                beat: 1,
                tick: 0,
            },
            14.0,
        ),
        (
            BarBeatTick {
                bar: 5,
                beat: 4,
                tick: 240,
            },
            15.75,
        ),
        (
            BarBeatTick {
                bar: 6,
                beat: 1,
                tick: 0,
            },
            17.0,
        ),
    ];

    for (bbt, target_beat) in cases {
        let beat = match timeline.bbt_to_beat(bbt) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "BBT 转拍失败：{e}");
                return;
            }
        };
        assert!(approx_eq(beat, target_beat, 1e-9));

        let round_bbt = match timeline.beat_to_bbt(beat) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "拍转 BBT 失败：{e}");
                return;
            }
        };
        assert_eq!(round_bbt, bbt);

        let sec = match timeline.bbt_to_seconds(bbt) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "BBT 转秒失败：{e}");
                return;
            }
        };
        let back_bbt = match timeline.seconds_to_bbt(sec) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "秒转 BBT 失败：{e}");
                return;
            }
        };
        assert_eq!(back_bbt, bbt);
    }
}

#[test]
fn summary_aggregates_segments_and_bounds() {
    let meters = default_meter_map();
    let points = match (
        TempoPoint::new(0.0, 90.0, RampShape::LinearBeat),
        TempoPoint::new(4.0, 150.0, RampShape::Step),
        TempoPoint::new(8.0, 120.0, RampShape::Step),
    ) {
        (Ok(a), Ok(b), Ok(c)) => vec![a, b, c],
        _ => {
            assert!(false, "构建锚点失败");
            return;
        }
    };
    let timeline = match TempoRampTimeline::new(960, &points, &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };
    let summary = timeline.summary();
    assert_eq!(summary.segment_count, 2);
    assert_eq!(summary.meter_change_count, 1);
    assert_eq!(summary.unique_anchor_ticks.len(), 3);
    assert_eq!(summary.shape_counts.get("linear_beat"), Some(&1));
    assert_eq!(summary.shape_counts.get("step"), Some(&1));
    assert!(approx_eq(summary.min_bpm, 90.0, 1e-9));
    assert!(approx_eq(summary.max_bpm, 150.0, 1e-9));
    assert!(approx_eq(summary.tail_bpm, 120.0, 1e-9));
    assert!(summary.covered_seconds > 0.0);
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    assert!(matches!(
        TempoPoint::new(0.0, 0.0, RampShape::Step),
        Err(TempoRampError::InvalidBpm { .. })
    ));
    assert!(matches!(
        TempoPoint::new(-1.0, 120.0, RampShape::Step),
        Err(TempoRampError::InvalidBeatPosition { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(TempoRampError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(TempoRampError::InvalidTimeSignature { .. })
    ));

    let meters = default_meter_map();
    let empty_err = TempoRampTimeline::new(960, &[], &meters);
    assert!(matches!(empty_err, Err(TempoRampError::EmptyTempoMap)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("速度曲线映射表不能为空"));
    }

    let missing_initial: BTreeMap<u64, TimeSignature> = BTreeMap::new();
    let p0 = match TempoPoint::new(0.0, 120.0, RampShape::Step) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建锚点失败：{e}");
            return;
        }
    };
    assert!(matches!(
        TempoRampTimeline::new(960, &[p0], &missing_initial),
        Err(TempoRampError::EmptyMeterMap)
    ));

    let p1 = match TempoPoint::new(2.0, 120.0, RampShape::Step) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建锚点失败：{e}");
            return;
        }
    };
    assert!(matches!(
        TempoRampTimeline::new(960, &[p1, p0], &meters),
        Err(TempoRampError::NonMonotonicAnchor { .. })
    ));
    assert!(matches!(
        TempoRampTimeline::new(0, &[p0], &meters),
        Err(TempoRampError::InvalidPpq { .. })
    ));

    let timeline = match TempoRampTimeline::new(960, &[p0], &meters) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建时间轴失败：{e}");
            return;
        }
    };
    assert!(matches!(
        timeline.bbt_to_beat(BarBeatTick {
            bar: 1,
            beat: 5,
            tick: 0
        }),
        Err(TempoRampError::InvalidBarBeatTick { .. })
    ));
    assert!(matches!(
        timeline.seconds_to_beat(-0.1),
        Err(TempoRampError::InvalidTimePosition { .. })
    ));
}
