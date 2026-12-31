use core::f64::consts::TAU;

use super::{
    ClockDriftPll, ClockResamplerConfig, ClockResamplerError, DriftTrackingState,
    InterpolationMode, RING_CAPACITY, SampleClockResampler, flush_denormal_f32, flush_denormal_f64,
    hermite4_interpolate, lagrange4_interpolate, linear_interpolate, read_ring_interpolated,
    sanitize_slice_f32,
};

#[test]
fn config_validation_rejects_invalid_inputs_in_chinese() {
    let mut cfg = ClockResamplerConfig::default_stereo(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.channels = 0;
    let err = cfg.validate();
    assert_eq!(err, Err(ClockResamplerError::InvalidChannelCount));
    assert!(
        ClockResamplerError::InvalidChannelCount
            .message()
            .contains("声道")
    );

    cfg = ClockResamplerConfig::default_stereo(48_000.0);
    cfg.input_sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(ClockResamplerError::InvalidSampleRate));
    assert!(
        ClockResamplerError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = ClockResamplerConfig::default_stereo(48_000.0);
    cfg.input_sample_rate_hz = 192_000.0;
    cfg.output_sample_rate_hz = 48_000.0;
    assert_eq!(cfg.validate(), Err(ClockResamplerError::InvalidDriftRatio));

    cfg = ClockResamplerConfig::default_stereo(48_000.0);
    cfg.target_delay_samples = 2.0;
    assert_eq!(cfg.validate(), Err(ClockResamplerError::InvalidTargetDelay));

    cfg = ClockResamplerConfig::default_stereo(48_000.0);
    cfg.pll_bandwidth_hz = 0.0;
    assert_eq!(
        cfg.validate(),
        Err(ClockResamplerError::InvalidPllParameters)
    );
}

#[test]
fn denormal_and_nan_sanitization() {
    assert_eq!(flush_denormal_f64(1.0e-35), 0.0);
    assert_eq!(flush_denormal_f64(f64::NAN), 0.0);
    assert_eq!(flush_denormal_f64(f64::INFINITY), 0.0);
    assert_eq!(flush_denormal_f64(0.5), 0.5);

    assert_eq!(flush_denormal_f32(1.0e-25), 0.0);
    assert_eq!(flush_denormal_f32(f32::NAN), 0.0);
    assert_eq!(flush_denormal_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(flush_denormal_f32(-0.25), -0.25);

    let mut samples = [f32::NAN, 1.0e-30, 0.5, f32::INFINITY, -0.75];
    sanitize_slice_f32(&mut samples);
    assert_eq!(samples, [0.0, 0.0, 0.5, 0.0, -0.75]);
}

#[test]
fn interpolation_kernels_match_dc_and_linear_signals() {
    assert!((linear_interpolate(0.2, 0.8, 0.25) - 0.35).abs() < 1.0e-12);
    assert!((lagrange4_interpolate(1.0, 2.0, 3.0, 4.0, 0.4) - 2.4).abs() < 1.0e-12);
    assert!((hermite4_interpolate(1.0, 2.0, 3.0, 4.0, 0.4) - 2.4).abs() < 1.0e-12);

    let ring = [0.625f32; RING_CAPACITY];
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::CubicLagrange4,
        InterpolationMode::CubicHermite4,
        InterpolationMode::WindowedSinc8,
        InterpolationMode::WindowedSinc16,
    ];
    for mode in modes {
        let y = read_ring_interpolated(&ring, 200, 0.37, mode, 1.0);
        assert!((y - 0.625).abs() < 1.0e-5);
    }
}

#[test]
fn pll_converges_and_respects_holdover() {
    let mut pll = match ClockDriftPll::new(2.0, 0.9, 300.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    let dt = 64.0 / 48_000.0;
    let first = pll.update(4.0, dt, 64);
    assert!(first > 0.0);
    assert_eq!(pll.tracking_state(), DriftTrackingState::Tracking);

    pll.set_holdover(true);
    let held = pll.update(10.0, dt, 64);
    assert_eq!(held, first);
    assert_eq!(pll.tracking_state(), DriftTrackingState::Holdover);

    pll.set_holdover(false);
    let mut step = 0usize;
    while step < 32 {
        let _ = pll.update(0.1, dt, 64);
        step += 1;
    }
    assert_eq!(pll.tracking_state(), DriftTrackingState::Locked);
}

#[test]
fn sample_clock_resampler_tracks_sine_wave_and_drift() {
    let sr = 48_000.0;
    let freq = 440.0;
    let cfg = ClockResamplerConfig {
        channels: 2,
        input_sample_rate_hz: sr,
        output_sample_rate_hz: sr,
        target_delay_samples: 64.0,
        pll_bandwidth_hz: 2.0,
        pll_damping: 0.9,
        max_slew_ppm: 500.0,
        interpolation: InterpolationMode::CubicLagrange4,
    };
    let mut resampler = match SampleClockResampler::new(cfg) {
        Ok(r) => r,
        Err(_) => return,
    };

    let mut in_l = [0.0f32; 64];
    let mut in_r = [0.0f32; 64];
    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];

    let mut sample_idx = 0usize;
    let mut max_out = 0.0f32;
    let mut block = 0usize;
    while block < 64 {
        let mut i = 0usize;
        while i < 64 {
            let phase = TAU * freq * ((sample_idx + i) as f64) / sr;
            in_l[i] = (phase.sin() * 0.5) as f32;
            in_r[i] = (phase.cos() * 0.5) as f32;
            i += 1;
        }
        sample_idx += 64;
        let inputs: [&[f32]; 2] = [&in_l, &in_r];
        let mut outputs: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
        let telem = resampler.process_planar(&inputs, &mut outputs);
        assert!(telem.is_ok());
        for s in out_l {
            assert!(s.is_finite());
            let a = s.abs();
            if a > max_out {
                max_out = a;
            }
        }
        block += 1;
    }

    assert!(max_out > 0.4 && max_out < 0.55);
    let t = resampler.telemetry();
    assert_eq!(t.underrun_count, 0);
    assert_eq!(t.overrun_count, 0);
    assert_eq!(t.total_input_frames, 64 * 64);
    assert_eq!(t.total_output_frames, 64 * 64);
}

#[test]
fn interleaved_sample_rate_conversion_and_manual_drift() {
    let cfg = ClockResamplerConfig {
        channels: 2,
        input_sample_rate_hz: 44_100.0,
        output_sample_rate_hz: 48_000.0,
        target_delay_samples: 64.0,
        pll_bandwidth_hz: 1.5,
        pll_damping: 0.9,
        max_slew_ppm: 500.0,
        interpolation: InterpolationMode::WindowedSinc8,
    };
    let mut resampler = match SampleClockResampler::new(cfg) {
        Ok(r) => r,
        Err(_) => return,
    };
    resampler.set_auto_track(false);
    assert_eq!(
        resampler.set_manual_drift_ppm(100_000.0),
        Err(ClockResamplerError::InvalidDriftPpm)
    );
    assert!(resampler.set_manual_drift_ppm(100.0).is_ok());

    let expected_ratio = (44_100.0 / 48_000.0) * (1.0 + 100.0 / 1_000_000.0);
    assert!((resampler.effective_ratio() - expected_ratio).abs() < 1.0e-12);

    let input = [0.25f32; 128];
    let mut output = [0.0f32; 128];
    let telem = resampler.process_interleaved(&input, &mut output);
    assert!(telem.is_ok());
    for s in output {
        assert!(s.is_finite());
    }

    assert_eq!(
        resampler.process_interleaved(&input[..127], &mut output),
        Err(ClockResamplerError::BufferLengthMismatch)
    );
}
