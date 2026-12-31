use super::*;

fn sine_sample(phase: f64) -> f32 {
    let mut wrapped = phase;
    let two_pi = 2.0 * PI;
    while wrapped >= two_pi {
        wrapped -= two_pi;
    }
    while wrapped < 0.0 {
        wrapped += two_pi;
    }
    let sign = if wrapped > PI { -1.0 } else { 1.0 };
    let in_half = if wrapped > PI { wrapped - PI } else { wrapped };
    let in_quad = if in_half > FRAC_PI_2 {
        PI - in_half
    } else {
        in_half
    };
    let (s, _) = sin_cos_first_quadrant(in_quad);
    (sign * s) as f32
}

#[test]
fn classic_autowah_preset_valid_across_standard_rates() -> Result<(), DynamicResonantLpfError> {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        let cfg = DynamicResonantLpfConfig::classic_autowah(sr)?;
        assert!(DynamicResonantLpfDsp::new(cfg).is_ok());
    }
    Ok(())
}

#[test]
fn invalid_config_returns_chinese_errors() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let cases = [
        (
            DynamicResonantLpfConfig {
                sample_rate_hz: 1_000.0,
                ..base
            },
            DynamicResonantLpfError::InvalidSampleRate,
        ),
        (
            DynamicResonantLpfConfig {
                min_cutoff_hz: 5_000.0,
                max_cutoff_hz: 2_000.0,
                ..base
            },
            DynamicResonantLpfError::InvalidCutoffRange,
        ),
        (
            DynamicResonantLpfConfig {
                resonance: 1.2,
                ..base
            },
            DynamicResonantLpfError::InvalidResonance,
        ),
        (
            DynamicResonantLpfConfig {
                sensitivity: 0.0,
                ..base
            },
            DynamicResonantLpfError::InvalidSensitivity,
        ),
        (
            DynamicResonantLpfConfig {
                attack_ms: 0.01,
                ..base
            },
            DynamicResonantLpfError::InvalidAttackMs,
        ),
        (
            DynamicResonantLpfConfig {
                release_ms: 5_000.0,
                ..base
            },
            DynamicResonantLpfError::InvalidReleaseMs,
        ),
        (
            DynamicResonantLpfConfig { drive: 9.0, ..base },
            DynamicResonantLpfError::InvalidDrive,
        ),
        (
            DynamicResonantLpfConfig {
                dry_wet_mix: -0.2,
                ..base
            },
            DynamicResonantLpfError::InvalidDryWetMix,
        ),
        (
            DynamicResonantLpfConfig {
                output_gain_db: 30.0,
                ..base
            },
            DynamicResonantLpfError::InvalidOutputGainDb,
        ),
    ];

    for (cfg, expected) in cases {
        let err = DynamicResonantLpfDsp::new(cfg).err();
        assert_eq!(err, Some(expected));
        assert!(!expected.message_zh().is_empty());
        assert!(expected.message_zh().chars().any(|c| !c.is_ascii()));
    }
    Ok(())
}

#[test]
fn silence_in_produces_silence_out() -> Result<(), DynamicResonantLpfError> {
    let cfg = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let mut dsp = DynamicResonantLpfDsp::new(cfg)?;
    for _ in 0..512 {
        let out = dsp.process_mono_sample(0.0);
        assert_eq!(out, 0.0);
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.envelope_level, 0.0);
    assert_eq!(tel.peak_output, 0.0);
    assert!((tel.cutoff_left_hz - 180.0).abs() < 1e-3);
    Ok(())
}

#[test]
fn up_sweep_opens_cutoff_and_releases_downward() -> Result<(), DynamicResonantLpfError> {
    let cfg = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let mut dsp = DynamicResonantLpfDsp::new(cfg)?;
    for _ in 0..2_000 {
        let _ = dsp.process_mono_sample(0.8);
    }
    let peak_cutoff = dsp.telemetry().cutoff_left_hz;
    assert!(peak_cutoff > 2_500.0);

    for _ in 0..16_000 {
        let _ = dsp.process_mono_sample(0.0);
    }
    let released_cutoff = dsp.telemetry().cutoff_left_hz;
    assert!(released_cutoff < 300.0);
    Ok(())
}

#[test]
fn down_sweep_lowers_cutoff_on_loud_input() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let cfg = DynamicResonantLpfConfig {
        direction: SweepDirection::Down,
        ..base
    };
    let mut dsp = DynamicResonantLpfDsp::new(cfg)?;
    let initial_cutoff = dsp.telemetry().cutoff_left_hz;
    assert!((initial_cutoff - 3_200.0).abs() < 1.0);

    for _ in 0..2_000 {
        let _ = dsp.process_mono_sample(0.8);
    }
    assert!(dsp.telemetry().cutoff_left_hz < 300.0);
    Ok(())
}

#[test]
fn lowpass_attenuates_high_frequency_when_closed() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let cfg = DynamicResonantLpfConfig {
        min_cutoff_hz: 200.0,
        max_cutoff_hz: 400.0,
        resonance: 0.2,
        sensitivity: 0.5,
        drive: 0.0,
        ..base
    };
    let mut dsp = DynamicResonantLpfDsp::new(cfg)?;
    let mut max_low = 0.0_f32;
    let mut max_high = 0.0_f32;

    for i in 0..4_800 {
        let phase = 2.0 * PI * 100.0 * (i as f64) / 48_000.0;
        let y = dsp.process_mono_sample(sine_sample(phase) * 0.2);
        if i > 2_400 && y.abs() > max_low {
            max_low = y.abs();
        }
    }
    dsp.reset();
    for i in 0..4_800 {
        let phase = 2.0 * PI * 6_000.0 * (i as f64) / 48_000.0;
        let y = dsp.process_mono_sample(sine_sample(phase) * 0.2);
        if i > 2_400 && y.abs() > max_high {
            max_high = y.abs();
        }
    }
    assert!(max_low > max_high * 15.0);
    Ok(())
}

#[test]
fn unlinked_stereo_tracks_channels_independently() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let cfg = DynamicResonantLpfConfig {
        stereo_link: false,
        ..base
    };
    let mut dsp = DynamicResonantLpfDsp::new(cfg)?;
    for _ in 0..2_000 {
        let _ = dsp.process_stereo_frame(0.9, 0.0);
    }
    let tel = dsp.telemetry();
    assert!(tel.cutoff_left_hz > 2_500.0);
    assert!((tel.cutoff_right_hz - 180.0).abs() < 1e-2);
    Ok(())
}

#[test]
fn rms_detector_tracks_energy_smoothly() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let cfg = DynamicResonantLpfConfig {
        detector_mode: DetectorMode::Rms,
        attack_ms: 10.0,
        release_ms: 80.0,
        ..base
    };
    let mut dsp = DynamicResonantLpfDsp::new(cfg)?;
    for i in 0..4_800 {
        let phase = 2.0 * PI * 440.0 * (i as f64) / 48_000.0;
        let _ = dsp.process_mono_sample(sine_sample(phase) * 0.5);
    }
    assert!(dsp.telemetry().envelope_level > 0.7);
    Ok(())
}

#[test]
fn resonance_boosts_magnitude_at_cutoff() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let low_res = DynamicResonantLpfDsp::new(DynamicResonantLpfConfig {
        resonance: 0.0,
        ..base
    })?;
    let high_res = DynamicResonantLpfDsp::new(DynamicResonantLpfConfig {
        resonance: 0.9,
        ..base
    })?;
    let m_low = low_res.magnitude_response_at_hz(1_000.0, 1_000.0);
    let m_high = high_res.magnitude_response_at_hz(1_000.0, 1_000.0);
    assert!(m_high > m_low * 4.0);
    Ok(())
}

#[test]
fn bypass_and_buffer_validation_work() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let mut dsp = DynamicResonantLpfDsp::new(DynamicResonantLpfConfig {
        bypassed: true,
        ..base
    })?;
    let mut l = [0.25_f32, -0.5, 0.75];
    let mut r = [0.1_f32, -0.2, 0.3];
    dsp.process_stereo_block(&mut l, &mut r)?;
    assert_eq!(l, [0.25, -0.5, 0.75]);
    assert_eq!(r, [0.1, -0.2, 0.3]);

    let mut short_r = [0.1_f32, -0.2];
    assert_eq!(
        dsp.process_stereo_block(&mut l, &mut short_r),
        Err(DynamicResonantLpfError::InvalidBufferShape)
    );

    let mut odd_interleaved = [0.1_f32, 0.2, 0.3];
    assert_eq!(
        dsp.process_interleaved_stereo(&mut odd_interleaved),
        Err(DynamicResonantLpfError::InvalidBufferShape)
    );
    Ok(())
}

#[test]
fn high_resonance_and_non_finite_inputs_stay_stable() -> Result<(), DynamicResonantLpfError> {
    let base = DynamicResonantLpfConfig::classic_autowah(48_000.0)?;
    let mut dsp = DynamicResonantLpfDsp::new(DynamicResonantLpfConfig {
        resonance: 0.98,
        drive: 3.5,
        ..base
    })?;
    for i in 0..4_000 {
        let x = match i % 20 {
            0 => f32::NAN,
            10 => f32::INFINITY,
            15 => f32::NEG_INFINITY,
            k if k < 10 => 1.2,
            _ => -1.2,
        };
        let (l, r) = dsp.process_stereo_frame(x, -x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() < 16.0);
        assert!(r.abs() < 16.0);
    }
    assert!(dsp.telemetry().saturated_samples > 0);
    Ok(())
}

#[test]
fn core_math_helpers_are_accurate() {
    assert!((sqrt_f64(2.0) - SQRT_2).abs() < 1e-12);
    assert!((exp_f64(0.0) - 1.0).abs() < 1e-12);
    assert!((exp_f64(LN_2) - 2.0).abs() < 1e-11);
    assert!((ln_f64(2.0) - LN_2).abs() < 1e-12);
    assert!((pow2_f64(3.0) - 8.0).abs() < 1e-10);
    assert!((tan_warp_f64(FRAC_PI_4) - 1.0).abs() < 1e-10);
    assert!(tanh_sat_f64(10.0) <= 1.0);
    assert!(tanh_sat_f64(-10.0) >= -1.0);
    assert_eq!(tanh_sat_f64(0.0), 0.0);
}
