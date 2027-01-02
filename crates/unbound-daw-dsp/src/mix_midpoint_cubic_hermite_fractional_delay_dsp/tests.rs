use super::{
    CubicHermiteDelayLine, DelayConfig, DelayError, TapConfig, hermite_catmull_rom, ms_to_samples,
    samples_to_ms, smoothing_coeff_from_time_ms,
};

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn config_and_buffer_validation() -> Result<(), DelayError> {
    assert_eq!(
        DelayConfig::new(4000.0, 0.5, 0.2, 0.1, 0.5, true),
        Err(DelayError::InvalidSampleRate)
    );
    assert_eq!(
        DelayConfig::new(48000.0, 1.0, 0.2, 0.1, 0.5, true),
        Err(DelayError::InvalidSmoothingCoeff)
    );
    assert_eq!(
        DelayConfig::new(48000.0, 0.5, 1.0, 0.1, 0.5, true),
        Err(DelayError::InvalidFeedbackGain)
    );
    assert_eq!(
        DelayConfig::new(48000.0, 0.5, -1.0, 0.1, 0.5, true),
        Err(DelayError::InvalidFeedbackGain)
    );
    assert_eq!(
        DelayConfig::new(48000.0, 0.5, 0.2, 1.0, 0.5, true),
        Err(DelayError::InvalidDampingCoeff)
    );
    assert_eq!(
        DelayConfig::new(48000.0, 0.5, 0.2, 0.1, 1.2, true),
        Err(DelayError::InvalidWetMix)
    );

    let cfg = DelayConfig::new(48000.0, 0.5, 0.0, 0.0, 1.0, false)?;
    let tap = TapConfig::new(4.0, 1.0, 1.0, true)?;
    assert_eq!(
        CubicHermiteDelayLine::<12, 1>::new(cfg, [tap]).err(),
        Some(DelayError::InvalidBufferSize)
    );
    assert_eq!(
        CubicHermiteDelayLine::<4, 1>::new(cfg, [tap]).err(),
        Some(DelayError::InvalidBufferSize)
    );
    assert_eq!(
        CubicHermiteDelayLine::<16, 0>::new(cfg, []).err(),
        Some(DelayError::InvalidTapCount)
    );
    let too_small = TapConfig::new(1.5, 1.0, 0.0, true);
    assert_eq!(too_small, Err(DelayError::InvalidDelaySamples));
    let too_large = TapConfig::new(13.0, 1.0, 0.0, true)?;
    assert_eq!(
        CubicHermiteDelayLine::<16, 1>::new(cfg, [too_large]).err(),
        Some(DelayError::InvalidDelaySamples)
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        DelayError::InvalidSampleRate,
        DelayError::InvalidBufferSize,
        DelayError::InvalidTapCount,
        DelayError::InvalidDelaySamples,
        DelayError::InvalidDelayMs,
        DelayError::InvalidSmoothingCoeff,
        DelayError::InvalidSmoothingTimeMs,
        DelayError::InvalidFeedbackGain,
        DelayError::InvalidDampingCoeff,
        DelayError::InvalidTapGain,
        DelayError::InvalidTapFeedbackWeight,
        DelayError::InvalidTapIndex,
        DelayError::InvalidWetMix,
        DelayError::InvalidInputSample,
        DelayError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn hermite_reproduces_polynomials_and_endpoints() {
    assert!(approx_eq(
        hermite_catmull_rom(2.0, 5.0, 9.0, 14.0, 0.0),
        5.0,
        1.0e-6
    ));
    assert!(approx_eq(
        hermite_catmull_rom(2.0, 5.0, 9.0, 14.0, 1.0),
        9.0,
        1.0e-6
    ));
    let t = 0.37_f32;
    let linear = hermite_catmull_rom(-1.0, 0.0, 1.0, 2.0, t);
    assert!(approx_eq(linear, t, 1.0e-5));
    let quad = hermite_catmull_rom(1.0, 0.0, 1.0, 4.0, t);
    assert!(approx_eq(quad, t * t, 1.0e-5));
    let cubic_mid = hermite_catmull_rom(-1.0, 0.0, 1.0, 8.0, 0.5);
    assert!(approx_eq(cubic_mid, 0.125, 1.0e-5));
    let cubic = hermite_catmull_rom(-1.0, 0.0, 1.0, 8.0, t);
    let expected_cubic = t - 3.0 * t * t + 3.0 * t * t * t;
    assert!(approx_eq(cubic, expected_cubic, 1.0e-5));
    assert!(approx_eq(
        hermite_catmull_rom(1.0, 2.0, 3.0, 4.0, f32::NAN),
        2.0,
        1.0e-6
    ));
}

#[test]
fn integer_and_midpoint_fractional_impulse_response() -> Result<(), DelayError> {
    let cfg = DelayConfig::new(48000.0, 0.0, 0.0, 0.0, 1.0, false)?;
    let tap = TapConfig::new(4.0, 1.0, 0.0, true)?;
    let mut line = CubicHermiteDelayLine::<16, 1>::new(cfg, [tap])?;
    let mut out = [0.0_f32; 8];
    let input = [1.0_f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    line.process_block(&input, &mut out)?;
    assert!(approx_eq(out[4], 1.0, 1.0e-6));
    for (idx, val) in out.iter().enumerate() {
        if idx != 4 {
            assert!(approx_eq(*val, 0.0, 1.0e-6));
        }
    }

    line.reset();
    line.set_tap_delay_samples(0, 4.5)?;
    line.snap_delays_to_target();
    let mut frac_out = [0.0_f32; 8];
    line.process_block(&input, &mut frac_out)?;
    assert!(approx_eq(frac_out[3], -0.0625, 1.0e-5));
    assert!(approx_eq(frac_out[4], 0.5625, 1.0e-5));
    assert!(approx_eq(frac_out[5], 0.5625, 1.0e-5));
    assert!(approx_eq(frac_out[6], -0.0625, 1.0e-5));
    let sum: f32 = frac_out.iter().sum();
    assert!(approx_eq(sum, 1.0, 1.0e-5));
    Ok(())
}

#[test]
fn multitap_parallel_read_combines_distinct_delays() -> Result<(), DelayError> {
    let cfg = DelayConfig::new(48000.0, 0.0, 0.0, 0.0, 1.0, false)?;
    let taps = [
        TapConfig::new(3.0, 0.5, 0.0, true)?,
        TapConfig::new(6.0, 0.25, 0.0, true)?,
        TapConfig::disabled(2.0)?,
    ];
    let mut line = CubicHermiteDelayLine::<32, 3>::new(cfg, taps)?;
    let mut mixed = [0.0_f32; 8];
    let mut per_tap = [[0.0_f32; 3]; 8];
    for n in 0..8 {
        let x = if n == 0 { 1.0 } else { 0.0 };
        let (y, t) = line.process_sample_multitap(x)?;
        mixed[n] = y;
        per_tap[n] = t;
    }
    assert!(approx_eq(mixed[3], 0.5, 1.0e-6));
    assert!(approx_eq(per_tap[3][0], 0.5, 1.0e-6));
    assert!(approx_eq(mixed[6], 0.25, 1.0e-6));
    assert!(approx_eq(per_tap[6][1], 0.25, 1.0e-6));
    for row in &per_tap {
        assert!(approx_eq(row[2], 0.0, 1.0e-6));
    }
    Ok(())
}

#[test]
fn first_order_smoothing_glides_delay_and_tracks_doppler() -> Result<(), DelayError> {
    let smooth = smoothing_coeff_from_time_ms(1.0, 48000.0)?;
    assert!(smooth > 0.9 && smooth < 1.0);
    let cfg = DelayConfig::new(48000.0, smooth, 0.0, 0.0, 1.0, false)?;
    let tap = TapConfig::new(4.0, 1.0, 0.0, true)?;
    let mut line = CubicHermiteDelayLine::<64, 1>::new(cfg, [tap])?;
    line.set_tap_delay_samples(0, 12.0)?;
    let mut prev = line.current_delay_samples(0)?;
    for _ in 0..20 {
        let _ = line.process_sample(0.0)?;
        let cur = line.current_delay_samples(0)?;
        assert!(cur > prev && cur < 12.0);
        let ratio = line.last_doppler_ratio(0)?;
        assert!(ratio < 1.0 && ratio > 0.0);
        prev = cur;
    }
    for _ in 0..1000 {
        let _ = line.process_sample(0.0)?;
    }
    assert!(approx_eq(line.current_delay_samples(0)?, 12.0, 1.0e-3));
    Ok(())
}

#[test]
fn damped_feedback_attenuates_high_frequency_energy() -> Result<(), DelayError> {
    let cfg_undamped = DelayConfig::new(48000.0, 0.0, 0.65, 0.0, 1.0, false)?;
    let cfg_damped = DelayConfig::new(48000.0, 0.0, 0.65, 0.7, 1.0, false)?;
    let tap = TapConfig::new(8.0, 1.0, 1.0, true)?;
    let mut undamped = CubicHermiteDelayLine::<32, 1>::new(cfg_undamped, [tap])?;
    let mut damped = CubicHermiteDelayLine::<32, 1>::new(cfg_damped, [tap])?;
    let mut energy_undamped = 0.0_f32;
    let mut energy_damped = 0.0_f32;
    for n in 0..64 {
        let x = if n < 8 {
            if n % 2 == 0 { 1.0 } else { -1.0 }
        } else {
            0.0
        };
        let yu = undamped.process_sample(x)?;
        let yd = damped.process_sample(x)?;
        if n >= 8 {
            energy_undamped += yu * yu;
            energy_damped += yd * yd;
        }
    }
    assert!(energy_undamped > 0.0);
    assert!(energy_damped < energy_undamped);
    Ok(())
}

#[test]
fn soft_limit_feedback_and_error_guards() -> Result<(), DelayError> {
    let cfg = DelayConfig::new(48000.0, 0.0, 0.9, 0.0, 1.0, true)?;
    let tap = TapConfig::new(4.0, 1.0, 1.0, true)?;
    let mut line = CubicHermiteDelayLine::<16, 1>::new(cfg, [tap])?;
    for _ in 0..8 {
        let _ = line.process_sample(3.0)?;
    }
    let tel = line.telemetry();
    assert!(tel.feedback_clipped_count() > 0);
    assert!(tel.processed_frames() == 8);
    assert!(tel.last_peak().is_finite());

    assert_eq!(
        line.process_sample(f32::NAN),
        Err(DelayError::InvalidInputSample)
    );
    let mut out = [0.0_f32; 2];
    assert_eq!(
        line.process_block(&[0.0], &mut out),
        Err(DelayError::BufferLengthMismatch)
    );
    assert_eq!(line.tap(1), Err(DelayError::InvalidTapIndex));
    assert!(approx_eq(ms_to_samples(1.0, 48000.0)?, 48.0, 1.0e-5));
    assert!(approx_eq(samples_to_ms(48.0, 48000.0)?, 1.0, 1.0e-5));
    Ok(())
}

#[test]
fn sine_wave_fractional_delay_phase_accuracy() -> Result<(), DelayError> {
    let sr = 48000.0_f32;
    let freq = 500.0_f32;
    let delay = 7.5_f32;
    let cfg = DelayConfig::new(sr, 0.0, 0.0, 0.0, 1.0, false)?;
    let tap = TapConfig::new(delay, 1.0, 0.0, true)?;
    let mut line = CubicHermiteDelayLine::<64, 1>::new(cfg, [tap])?;
    let omega = 2.0 * core::f32::consts::PI * freq / sr;
    let mut max_err = 0.0_f32;
    for n in 0..64 {
        let x = (omega * (n as f32)).sin();
        let y = line.process_sample(x)?;
        if n >= 16 {
            let expected = (omega * ((n as f32) - delay)).sin();
            let err = (y - expected).abs();
            if err > max_err {
                max_err = err;
            }
        }
    }
    assert!(max_err < 0.005);
    Ok(())
}
