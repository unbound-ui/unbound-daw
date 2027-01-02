use super::{StereoTremoloProcessor, TremoloConfig, TremoloError, TremoloWaveformMode};

fn close_f32(a: f32, b: f32, tol: f32) -> bool {
    let d = a - b;
    if d < 0.0 { -d <= tol } else { d <= tol }
}

#[test]
fn test_default_config_valid_and_zero_depth_transparent() {
    let mut cfg = TremoloConfig::default();
    assert!(cfg.validate().is_ok());
    cfg.depth = 0.0;
    cfg.envelope_smooth_ms = 0.0;
    cfg.output_trim_db = 0.0;
    let created = StereoTremoloProcessor::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut proc_unit) = created {
        let mut idx = 0;
        while idx < 64 {
            let x = (idx as f32) * 0.01 - 0.3;
            let (l, r) = proc_unit.process_frame(x, -x);
            assert!(close_f32(l, x, 1.0e-5));
            assert!(close_f32(r, -x, 1.0e-5));
            idx += 1;
        }
    }
}

#[test]
fn test_invalid_configs_return_chinese_errors() {
    let mut cfg = TremoloConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        cfg.validate(),
        Err(TremoloError::InvalidSampleRate(
            "采样率必须为有限数且处于 8000 至 384000 Hz 范围内"
        ))
    );

    let mut cfg_rate = TremoloConfig::default();
    cfg_rate.rate_hz = 99.0;
    assert!(matches!(
        cfg_rate.validate(),
        Err(TremoloError::InvalidRateHz(_))
    ));

    let mut cfg_duty = TremoloConfig::default();
    cfg_duty.duty_cycle = 0.99;
    assert!(matches!(
        cfg_duty.validate(),
        Err(TremoloError::InvalidDutyCycle(_))
    ));

    let mut cfg_phase = TremoloConfig::default();
    cfg_phase.stereo_phase_offset_deg = 400.0;
    assert!(matches!(
        cfg_phase.validate(),
        Err(TremoloError::InvalidStereoPhaseOffset(_))
    ));

    let mut cfg_trim = TremoloConfig::default();
    cfg_trim.output_trim_db = 30.0;
    assert!(matches!(
        cfg_trim.validate(),
        Err(TremoloError::InvalidOutputTrimDb(_))
    ));
}

#[test]
fn test_sine_and_square_duty_cycle_morph() {
    let s0 = StereoTremoloProcessor::eval_waveform(0.0, 0.0, 0.5, 0.04);
    let s25 = StereoTremoloProcessor::eval_waveform(0.25, 0.0, 0.5, 0.04);
    let s75 = StereoTremoloProcessor::eval_waveform(0.75, 0.0, 0.5, 0.04);
    assert!(close_f32(s0, 0.5, 1.0e-3));
    assert!(close_f32(s25, 1.0, 1.0e-3));
    assert!(close_f32(s75, 0.0, 1.0e-3));

    let sq_high = StereoTremoloProcessor::eval_waveform(0.15, 1.0, 0.25, 0.02);
    let sq_low = StereoTremoloProcessor::eval_waveform(0.40, 1.0, 0.25, 0.02);
    let sq_wide = StereoTremoloProcessor::eval_waveform(0.40, 1.0, 0.75, 0.02);
    assert!(sq_high > 0.99);
    assert!(sq_low < 0.01);
    assert!(sq_wide > 0.99);

    let mid = StereoTremoloProcessor::eval_waveform(0.25, 0.5, 0.5, 0.04);
    assert!(close_f32(mid, 1.0, 1.0e-3));
}

#[test]
fn test_stereo_phase_offset_180_creates_opposite_modulation() {
    let cfg = TremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_hz: 4.0,
        depth: 1.0,
        waveform_morph: 0.0,
        duty_cycle: 0.5,
        edge_smoothing: 0.04,
        stereo_phase_offset_deg: 180.0,
        envelope_smooth_ms: 0.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let created = StereoTremoloProcessor::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut proc_unit) = created {
        let mut idx = 0;
        while idx < 3_000 {
            let _ = proc_unit.process_frame(1.0, 1.0);
            idx += 1;
        }
        let (l, r) = proc_unit.process_frame(1.0, 1.0);
        assert!(l > 0.95);
        assert!(r < 0.05);
        let tel = proc_unit.telemetry();
        assert!(tel.stereo_spread > 0.9);
        assert_eq!(tel.processed_frames, 3_001);
    }
}

#[test]
fn test_envelope_smoothing_limits_step_jump() {
    let cfg_fast = TremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_hz: 10.0,
        depth: 1.0,
        waveform_morph: 1.0,
        duty_cycle: 0.5,
        edge_smoothing: 0.002,
        stereo_phase_offset_deg: 0.0,
        envelope_smooth_ms: 0.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let mut cfg_smooth = cfg_fast;
    cfg_smooth.envelope_smooth_ms = 20.0;

    let p_fast = StereoTremoloProcessor::new(cfg_fast);
    let p_smooth = StereoTremoloProcessor::new(cfg_smooth);
    assert!(p_fast.is_ok());
    assert!(p_smooth.is_ok());
    if let (Ok(mut fast), Ok(mut smooth)) = (p_fast, p_smooth) {
        let mut prev_fast = 0.0;
        let mut prev_smooth = 0.0;
        let mut max_delta_fast = 0.0_f32;
        let mut max_delta_smooth = 0.0_f32;
        let mut idx = 0;
        while idx < 4_800 {
            let (fl, _) = fast.process_frame(1.0, 1.0);
            let (sl, _) = smooth.process_frame(1.0, 1.0);
            if idx > 0 {
                let df = if fl > prev_fast {
                    fl - prev_fast
                } else {
                    prev_fast - fl
                };
                let ds = if sl > prev_smooth {
                    sl - prev_smooth
                } else {
                    prev_smooth - sl
                };
                if df > max_delta_fast {
                    max_delta_fast = df;
                }
                if ds > max_delta_smooth {
                    max_delta_smooth = ds;
                }
            }
            prev_fast = fl;
            prev_smooth = sl;
            idx += 1;
        }
        assert!(max_delta_smooth < max_delta_fast * 0.25);
    }
}

#[test]
fn test_output_trim_db_and_buffer_apis() {
    let cfg = TremoloConfig {
        depth: 0.0,
        output_trim_db: 6.020_6,
        envelope_smooth_ms: 0.0,
        ..TremoloConfig::default()
    };
    let created = StereoTremoloProcessor::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut proc_unit) = created {
        let mut left = [0.25_f32; 8];
        let mut right = [0.5_f32; 8];
        assert!(
            proc_unit
                .process_stereo_in_place(&mut left, &mut right)
                .is_ok()
        );
        assert!(close_f32(left[7], 0.5, 1.0e-2));
        assert!(close_f32(right[7], 1.0, 1.0e-2));

        let mut short_r = [0.5_f32; 4];
        assert!(matches!(
            proc_unit.process_stereo_in_place(&mut left, &mut short_r),
            Err(TremoloError::BufferLengthMismatch(_))
        ));

        let mut odd = [0.1_f32; 3];
        assert!(matches!(
            proc_unit.process_interleaved_in_place(&mut odd),
            Err(TremoloError::OddInterleavedLength(_))
        ));

        let mut interleaved = [0.25_f32, 0.5_f32, -0.25_f32, -0.5_f32];
        assert!(
            proc_unit
                .process_interleaved_in_place(&mut interleaved)
                .is_ok()
        );
        assert!(close_f32(interleaved[0], 0.5, 1.0e-2));
        assert!(close_f32(interleaved[3], -1.0, 1.0e-2));
    }
}

#[test]
fn test_non_finite_input_sanitized_and_mode_setters() {
    let mut proc_unit = StereoTremoloProcessor::default();
    proc_unit.set_waveform_mode(TremoloWaveformMode::Square);
    assert!(close_f32(proc_unit.config().waveform_morph, 1.0, 1.0e-6));
    assert!(proc_unit.set_duty_cycle(0.3).is_ok());
    assert!(proc_unit.set_stereo_phase_offset_deg(90.0).is_ok());
    assert!(proc_unit.sync_phase_deg(45.0).is_ok());

    let (l, r) = proc_unit.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);

    let mut prof_l = [0.0_f32; 16];
    let mut prof_r = [0.0_f32; 16];
    assert!(
        proc_unit
            .estimate_modulation_profile(&mut prof_l, &mut prof_r)
            .is_ok()
    );
    assert!(prof_l[0].is_finite());
    assert!(prof_r[0].is_finite());

    proc_unit.reset_telemetry();
    assert_eq!(proc_unit.telemetry().processed_frames, 0);
    proc_unit.reset();
    assert!(close_f32(proc_unit.telemetry().phase_left, 0.0, 1.0e-6));
}
