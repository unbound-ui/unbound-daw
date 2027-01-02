use super::{
    CalibrationConfig, CalibrationError, Position3d, SpeakerChannel, SpeakerMeasurement,
    SurroundLayout, compute_calibration_plan, inverse_square_spl_delta_db,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn sample_5_1_measurements() -> Vec<SpeakerMeasurement> {
    vec![
        SpeakerMeasurement::new(SpeakerChannel::Left, 2.8, 77.5, false),
        SpeakerMeasurement::new(SpeakerChannel::Right, 3.0, 78.0, false),
        SpeakerMeasurement::new(SpeakerChannel::Center, 2.6, 80.5, false),
        SpeakerMeasurement::new(SpeakerChannel::Lfe, 3.5, 86.0, true),
        SpeakerMeasurement::new(SpeakerChannel::SurroundLeft, 2.1, 76.0, false),
        SpeakerMeasurement::new(SpeakerChannel::SurroundRight, 2.2, 76.5, false),
    ]
}

fn sample_7_1_4_measurements() -> Vec<SpeakerMeasurement> {
    let listener = Position3d::new(0.0, 0.0, 1.2);
    let specs = [
        (
            SpeakerChannel::Left,
            Position3d::new(-2.0, 2.6, 1.2),
            78.0,
            false,
        ),
        (
            SpeakerChannel::Right,
            Position3d::new(2.0, 2.6, 1.2),
            78.2,
            false,
        ),
        (
            SpeakerChannel::Center,
            Position3d::new(0.0, 2.8, 1.2),
            79.5,
            false,
        ),
        (
            SpeakerChannel::Lfe,
            Position3d::new(-1.5, 2.2, 0.3),
            87.0,
            false,
        ),
        (
            SpeakerChannel::SurroundLeft,
            Position3d::new(-2.2, 0.0, 1.2),
            77.0,
            false,
        ),
        (
            SpeakerChannel::SurroundRight,
            Position3d::new(2.2, 0.0, 1.2),
            77.2,
            false,
        ),
        (
            SpeakerChannel::RearLeft,
            Position3d::new(-1.8, -2.1, 1.2),
            76.8,
            false,
        ),
        (
            SpeakerChannel::RearRight,
            Position3d::new(1.8, -2.1, 1.2),
            77.1,
            true,
        ),
        (
            SpeakerChannel::TopFrontLeft,
            Position3d::new(-1.5, 1.5, 2.9),
            75.5,
            false,
        ),
        (
            SpeakerChannel::TopFrontRight,
            Position3d::new(1.5, 1.5, 2.9),
            75.8,
            false,
        ),
        (
            SpeakerChannel::TopRearLeft,
            Position3d::new(-1.5, -1.5, 2.9),
            75.2,
            false,
        ),
        (
            SpeakerChannel::TopRearRight,
            Position3d::new(1.5, -1.5, 2.9),
            75.4,
            false,
        ),
    ];
    specs
        .into_iter()
        .filter_map(|(ch, pos, spl, inv)| {
            SpeakerMeasurement::from_position(ch, listener, pos, spl, inv).ok()
        })
        .collect()
}

#[test]
fn aligns_5_1_array_to_farthest_speaker() {
    let config = CalibrationConfig::default_5_1();
    let measurements = sample_5_1_measurements();
    let plan = match compute_calibration_plan(&config, &measurements) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外校准错误：{err}");
            return;
        }
    };

    assert_eq!(plan.layout, SurroundLayout::Surround51);
    assert_eq!(plan.channels.len(), 6);
    assert_eq!(plan.reference_channel, SpeakerChannel::Lfe);
    assert!(approx_eq(plan.reference_distance_m, 3.5, 1e-9));
    assert!(plan.arrival_spread_ms() < 1e-9);
    assert!(plan.inverted_channels.contains(&SpeakerChannel::Lfe));
    assert_eq!(plan.inverted_channels.len(), 1);

    let lfe = match plan.channels.get(&SpeakerChannel::Lfe) {
        Some(value) => value,
        None => {
            assert!(false, "缺少低频效果声道结果");
            return;
        }
    };
    assert!(lfe.is_reference_farthest);
    assert!(approx_eq(lfe.delay_ms, 0.0, 1e-9));
    assert!(approx_eq(lfe.target_spl_db, 89.0, 1e-9));
    assert!(approx_eq(lfe.gain_trim_db, 3.0, 1e-9));
    assert!(approx_eq(lfe.linear_gain, 10_f64.powf(3.0 / 20.0), 1e-9));

    let ls = match plan.channels.get(&SpeakerChannel::SurroundLeft) {
        Some(value) => value,
        None => {
            assert!(false, "缺少左环绕声道结果");
            return;
        }
    };
    let expected_delay_ms = (1.4 / config.speed_of_sound_mps()) * 1000.0;
    assert!(approx_eq(ls.delay_ms, expected_delay_ms, 1e-9));
    assert!(ls.fractional_sample >= 0.0 && ls.fractional_sample < 1.0);
    assert!(approx_eq(
        f64::from(ls.delay_samples_int) + ls.fractional_sample,
        ls.delay_samples_exact,
        1e-9
    ));
}

#[test]
fn aligns_7_1_4_array_and_handles_integer_rounding() {
    let mut config = CalibrationConfig::default_7_1_4();
    config.allow_sub_sample_delay = false;
    config.sample_rate_hz = 96_000;
    let measurements = sample_7_1_4_measurements();
    assert_eq!(measurements.len(), SurroundLayout::Atmos714.channel_count());

    let plan = match compute_calibration_plan(&config, &measurements) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外校准错误：{err}");
            return;
        }
    };

    assert_eq!(plan.channels.len(), 12);
    assert!(plan.arrival_spread_ms() < 1e-9);
    assert!(plan.inverted_channels.contains(&SpeakerChannel::RearRight));
    for entry in plan.channels.values() {
        assert!(approx_eq(entry.fractional_sample, 0.0, 1e-12));
    }

    let report = plan.format_report_zh();
    assert!(report.contains("7.1.4 沉浸声"));
    assert!(report.contains("反相"));
    assert!(report.contains("96000 Hz"));
}

#[test]
fn rejects_missing_and_duplicate_and_unexpected_channels() {
    let config = CalibrationConfig::default_5_1();
    let mut missing = sample_5_1_measurements();
    missing.pop();
    match compute_calibration_plan(&config, &missing) {
        Err(CalibrationError::MissingChannels { missing: list }) => {
            assert_eq!(list, vec![SpeakerChannel::SurroundRight]);
        }
        other => assert!(false, "预期缺少声道错误，实际：{other:?}"),
    }

    let mut dup = sample_5_1_measurements();
    dup.push(SpeakerMeasurement::new(
        SpeakerChannel::Left,
        2.8,
        77.5,
        false,
    ));
    match compute_calibration_plan(&config, &dup) {
        Err(CalibrationError::DuplicateChannel {
            channel: SpeakerChannel::Left,
        }) => {}
        other => assert!(false, "预期重复声道错误，实际：{other:?}"),
    }

    let mut extra = sample_5_1_measurements();
    extra.push(SpeakerMeasurement::new(
        SpeakerChannel::TopFrontLeft,
        2.5,
        77.0,
        false,
    ));
    match compute_calibration_plan(&config, &extra) {
        Err(CalibrationError::UnexpectedChannel {
            channel: SpeakerChannel::TopFrontLeft,
            layout: SurroundLayout::Surround51,
        }) => {}
        other => assert!(false, "预期非法声道错误，实际：{other:?}"),
    }
}

#[test]
fn rejects_budget_and_config_violations_in_chinese() {
    let mut config = CalibrationConfig::default_5_1();
    config.max_delay_ms = 2.0;
    let measurements = sample_5_1_measurements();
    match compute_calibration_plan(&config, &measurements) {
        Err(err @ CalibrationError::DelayExceedsBudget { .. }) => {
            assert!(err.to_string().contains("超过上限"));
        }
        other => assert!(false, "预期延迟超限错误，实际：{other:?}"),
    }

    let mut config = CalibrationConfig::default_5_1();
    config.max_trim_db = 1.0;
    match compute_calibration_plan(&config, &measurements) {
        Err(err @ CalibrationError::TrimExceedsBudget { .. }) => {
            assert!(err.to_string().contains("增益微调"));
        }
        other => assert!(false, "预期增益超限错误，实际：{other:?}"),
    }

    let mut bad_cfg = CalibrationConfig::default_5_1();
    bad_cfg.sample_rate_hz = 8_000;
    match compute_calibration_plan(&bad_cfg, &measurements) {
        Err(err @ CalibrationError::InvalidSampleRate { .. }) => {
            assert!(err.to_string().contains("采样率无效"));
        }
        other => assert!(false, "预期采样率无效错误，实际：{other:?}"),
    }
}

#[test]
fn validates_coordinates_and_inverse_square_law() {
    let listener = Position3d::new(0.0, 0.0, 1.2);
    let bad_pos = Position3d::new(f64::NAN, 1.0, 1.2);
    match SpeakerMeasurement::from_position(SpeakerChannel::Left, listener, bad_pos, 78.0, false) {
        Err(err @ CalibrationError::NonFiniteCoordinate { .. }) => {
            assert!(err.to_string().contains("非有限三维坐标"));
        }
        other => assert!(false, "预期非有限坐标错误，实际：{other:?}"),
    }

    match inverse_square_spl_delta_db(4.0, 2.0) {
        Some(delta) => assert!(approx_eq(delta, 20.0 * 2.0_f64.log10(), 1e-9)),
        None => assert!(false, "预期返回有效声压级差值"),
    }
    assert_eq!(inverse_square_spl_delta_db(0.0, 2.0), None);
}
