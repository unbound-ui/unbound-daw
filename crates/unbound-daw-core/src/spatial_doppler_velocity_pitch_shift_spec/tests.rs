use super::{
    DelaySmoothingMode, DopplerClampPolicy, DopplerDelayLineSpec, DopplerSampleState,
    DopplerSpecError, MotionVector3, SpeedOfSoundConfig,
};

fn default_spec(mode: DelaySmoothingMode) -> DopplerDelayLineSpec {
    DopplerDelayLineSpec::new(
        48_000.0,
        500.0,
        SpeedOfSoundConfig::standard(),
        DopplerClampPolicy::standard(),
        mode,
        0.25,
    )
    .ok()
    .or_else(|| None)
    .into_iter()
    .next()
    .unwrap_or(DopplerDelayLineSpec {
        sample_rate_hz: 48_000.0,
        max_distance_meters: 500.0,
        sound_config: SpeedOfSoundConfig::standard(),
        clamp_policy: DopplerClampPolicy::standard(),
        smoothing_mode: mode,
        smoothing_coeff: 0.25,
    })
}

#[test]
fn speed_of_sound_increases_with_temperature_and_humidity() {
    let cold = SpeedOfSoundConfig {
        ambient_temp_celsius: 0.0,
        humidity_percent: 0.0,
        pressure_hpa: 1013.25,
    };
    let warm = SpeedOfSoundConfig {
        ambient_temp_celsius: 20.0,
        humidity_percent: 0.0,
        pressure_hpa: 1013.25,
    };
    let humid = SpeedOfSoundConfig {
        ambient_temp_celsius: 20.0,
        humidity_percent: 100.0,
        pressure_hpa: 1013.25,
    };
    let c_cold = cold.compute_speed_of_sound_mps();
    let c_warm = warm.compute_speed_of_sound_mps();
    let c_humid = humid.compute_speed_of_sound_mps();
    assert!(c_cold.is_ok());
    assert!(c_warm.is_ok());
    assert!(c_humid.is_ok());
    if let (Ok(v_cold), Ok(v_warm), Ok(v_humid)) = (c_cold, c_warm, c_humid) {
        assert!((v_cold - 331.3).abs() < 1.0e-3);
        assert!(v_warm > v_cold + 10.0);
        assert!(v_humid > v_warm);
    }
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let bad_temp = SpeedOfSoundConfig {
        ambient_temp_celsius: -100.0,
        humidity_percent: 50.0,
        pressure_hpa: 1013.25,
    };
    let err = bad_temp.compute_speed_of_sound_mps();
    assert_eq!(err, Err(DopplerSpecError::InvalidTemperature));
    assert!(
        DopplerSpecError::InvalidTemperature
            .to_string()
            .contains("环境温度")
    );

    let bad_mach = DopplerClampPolicy {
        min_ratio: 0.5,
        max_ratio: 2.0,
        max_mach_fraction: 1.0,
        max_rate_per_sec: 4.0,
        max_delay_slew_samples_per_sample: 0.5,
    };
    assert_eq!(
        bad_mach.validate(),
        Err(DopplerSpecError::InvalidMachFraction)
    );
    assert!(
        DopplerSpecError::InvalidMachFraction
            .to_string()
            .contains("马赫数")
    );
}

#[test]
fn approaching_and_receding_sources_shift_pitch_correctly() {
    let spec = default_spec(DelaySmoothingMode::Linear);
    let listener_pos = MotionVector3::zero();
    let listener_vel = MotionVector3::zero();
    let source_pos = MotionVector3 {
        x: 50.0,
        y: 0.0,
        z: 0.0,
    };
    let approaching = MotionVector3 {
        x: -34.0,
        y: 0.0,
        z: 0.0,
    };
    let receding = MotionVector3 {
        x: 34.0,
        y: 0.0,
        z: 0.0,
    };

    let up = spec.compute_pitch_ratio(&source_pos, &approaching, &listener_pos, &listener_vel);
    let down = spec.compute_pitch_ratio(&source_pos, &receding, &listener_pos, &listener_vel);
    assert!(up.is_ok());
    assert!(down.is_ok());
    if let (Ok((r_up, clamped_up)), Ok((r_down, clamped_down))) = (up, down) {
        assert!(r_up > 1.0);
        assert!(r_down < 1.0);
        assert!(!clamped_up);
        assert!(!clamped_down);
    }
}

#[test]
fn supersonic_source_is_safely_clamped() {
    let spec = default_spec(DelaySmoothingMode::Linear);
    let listener_pos = MotionVector3::zero();
    let listener_vel = MotionVector3::zero();
    let source_pos = MotionVector3 {
        x: 100.0,
        y: 0.0,
        z: 0.0,
    };
    let supersonic = MotionVector3 {
        x: -600.0,
        y: 0.0,
        z: 0.0,
    };
    let res = spec.compute_pitch_ratio(&source_pos, &supersonic, &listener_pos, &listener_vel);
    assert!(res.is_ok());
    if let Ok((ratio, clamped)) = res {
        assert!(clamped);
        assert_eq!(ratio, spec.clamp_policy.max_ratio);
    }
}

#[test]
fn step_smoothing_limits_rate_and_delay_slew() {
    let spec = default_spec(DelaySmoothingMode::OnePoleAdaptive);
    let prev = DopplerSampleState::neutral();
    let listener_pos = MotionVector3::zero();
    let listener_vel = MotionVector3::zero();
    let source_pos = MotionVector3 {
        x: 200.0,
        y: 0.0,
        z: 0.0,
    };
    let fast_vel = MotionVector3 {
        x: -250.0,
        y: 0.0,
        z: 0.0,
    };
    let res = spec.step_smoothed_state(
        &prev,
        &source_pos,
        &fast_vel,
        &listener_pos,
        &listener_vel,
        0.01,
    );
    assert!(res.is_ok());
    if let Ok(next) = res {
        assert!(next.was_clamped);
        assert!(next.current_ratio <= 1.0 + 4.0 * 0.01 + 1.0e-9);
        assert!(next.current_delay_samples >= 0.0);
        assert!(next.target_delay_samples > next.current_delay_samples);
    }
}

#[test]
fn linear_and_hermite_interpolation_handle_wraparound() {
    let buffer = [0.0_f32, 1.0, 2.0, 3.0];
    let linear = default_spec(DelaySmoothingMode::Linear);
    let hermite = default_spec(DelaySmoothingMode::Hermite4Point);

    let l_val = linear.interpolate_sample(&buffer, 1.5);
    assert!(l_val.is_ok());
    if let Ok(v) = l_val {
        assert!((v - 1.5).abs() < 1.0e-6);
    }

    let h_val = hermite.interpolate_sample(&buffer, 1.0);
    assert!(h_val.is_ok());
    if let Ok(v) = h_val {
        assert!((v - 1.0).abs() < 1.0e-6);
    }

    let empty: [f32; 0] = [];
    assert_eq!(
        linear.interpolate_sample(&empty, 0.0),
        Err(DopplerSpecError::EmptyDelayBuffer)
    );
}

#[test]
fn telemetry_map_and_flags_use_btree_collections() {
    let spec = default_spec(DelaySmoothingMode::Hermite4Point);
    let state = DopplerSampleState {
        current_ratio: 1.25,
        current_delay_samples: 100.0,
        target_delay_samples: 150.0,
        was_clamped: true,
    };
    let map = spec.build_telemetry_map(&state);
    assert!(map.is_ok());
    if let Ok(m) = map {
        assert_eq!(m.len(), 5);
        assert!(m.contains_key("speed_of_sound_mps"));
    }
    let flags = spec.classify_active_flags(&state);
    assert!(flags.contains("clamped"));
    assert!(flags.contains("pitch_shifted"));
    assert!(flags.contains("delay_slewing"));
    assert!(flags.contains("hermite_4pt"));
}
