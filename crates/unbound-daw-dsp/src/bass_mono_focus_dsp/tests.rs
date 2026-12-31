use super::{
    BassMonoFocusConfig, BassMonoFocusError, BassMonoFocusProcessor, PI, abs_f64, db_to_linear,
    exp_core, ln_core, sin_cos_core, sqrt_core, validate_config,
};

fn make_sine_sample(freq_hz: f64, sample_rate_hz: f64, frame: usize, phase_rad: f64) -> f64 {
    let angle = 2.0 * PI * freq_hz * (frame as f64) / sample_rate_hz + phase_rad;
    let (s, _) = sin_cos_core(angle);
    s
}

#[test]
fn core_math_helpers_match_reference_accuracy() {
    assert!(abs_f64(sqrt_core(9.0) - 3.0) < 1.0e-12);
    assert!(abs_f64(sqrt_core(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(exp_core(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_core(1.0) - core::f64::consts::E) < 1.0e-10);
    assert!(abs_f64(ln_core(core::f64::consts::E) - 1.0) < 1.0e-10);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(-6.020_599_913_279_624) - 0.5) < 1.0e-9);
    let (s, c) = sin_cos_core(PI * 0.5);
    assert!(abs_f64(s - 1.0) < 1.0e-12);
    assert!(abs_f64(c) < 1.0e-12);
}

#[test]
fn config_validation_rejects_invalid_bounds_with_zh_messages() -> Result<(), BassMonoFocusError> {
    let base = BassMonoFocusConfig::mastering_preset(48_000.0)?;

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 8_000.0;
    assert_eq!(
        validate_config(bad_sr),
        Err(BassMonoFocusError::InvalidSampleRate)
    );

    let mut bad_fc = base;
    bad_fc.crossover_hz = 600.0;
    assert_eq!(
        validate_config(bad_fc),
        Err(BassMonoFocusError::InvalidCrossoverFrequency)
    );

    let mut bad_mono = base;
    bad_mono.mono_amount = 1.5;
    assert_eq!(
        validate_config(bad_mono),
        Err(BassMonoFocusError::InvalidMonoAmount)
    );

    let mut bad_order = base;
    bad_order.attack_ms = 50.0;
    bad_order.release_ms = 20.0;
    assert_eq!(
        validate_config(bad_order),
        Err(BassMonoFocusError::InvalidEnvelopeOrder)
    );

    assert!(
        BassMonoFocusError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );
    assert!(
        BassMonoFocusError::BufferLengthMismatch
            .message_zh()
            .contains("长度")
    );
    Ok(())
}

#[test]
fn full_mono_focus_collapses_low_frequency_side_energy() -> Result<(), BassMonoFocusError> {
    let sr = 48_000.0;
    let mut cfg = BassMonoFocusConfig::mastering_preset(sr)?;
    cfg.crossover_hz = 120.0;
    cfg.mono_amount = 1.0;
    cfg.dynamic_focus_depth = 0.0;
    cfg.transient_preserve = 0.0;
    let mut proc = BassMonoFocusProcessor::try_new(cfg)?;

    let frames = 24_000usize;
    let mut left = [0.0f64; 512];
    let mut right = [0.0f64; 512];
    let mut frame = 0usize;
    let mut tail_in_side_energy = 0.0;
    let mut tail_out_side_energy = 0.0;
    let mut tail_mid_energy = 0.0;

    while frame < frames {
        let mut i = 0usize;
        while i < left.len() {
            let f = frame + i;
            left[i] = 0.5 * make_sine_sample(55.0, sr, f, 0.0);
            right[i] = -0.5 * make_sine_sample(55.0, sr, f, 0.0);
            if frame + left.len() >= frames {
                let in_side = 0.5 * (left[i] - right[i]);
                tail_in_side_energy += in_side * in_side;
            }
            i += 1;
        }
        let _ = proc.process_block_in_place(&mut left, &mut right)?;
        if frame + left.len() >= frames {
            let mut j = 0usize;
            while j < left.len() {
                let mid = 0.5 * (left[j] + right[j]);
                let side = 0.5 * (left[j] - right[j]);
                tail_mid_energy += mid * mid;
                tail_out_side_energy += side * side;
                j += 1;
            }
        }
        frame += left.len();
    }

    let tel = proc.telemetry();
    assert!(tel.processed_frames == 24_064);
    assert!(tel.effective_mono_amount > 0.99);
    assert!(tel.low_side_rms < 1.0e-6);
    assert!(tail_out_side_energy < tail_in_side_energy * 0.01);
    assert!(tail_mid_energy < 1.0e-6);
    assert!(tel.low_correlation >= 0.99);
    Ok(())
}

#[test]
fn high_frequency_stereo_image_is_preserved() -> Result<(), BassMonoFocusError> {
    let sr = 48_000.0;
    let mut cfg = BassMonoFocusConfig::mastering_preset(sr)?;
    cfg.crossover_hz = 100.0;
    cfg.mono_amount = 1.0;
    cfg.high_width = 1.0;
    let mut proc = BassMonoFocusProcessor::try_new(cfg)?;

    let mut left = [0.0f64; 512];
    let mut right = [0.0f64; 512];
    let mut block = 0usize;
    let mut high_side_energy = 0.0;
    while block < 16 {
        let mut i = 0usize;
        while i < left.len() {
            let f = block * left.len() + i;
            left[i] = 0.4 * make_sine_sample(4_000.0, sr, f, 0.0);
            right[i] = -0.4 * make_sine_sample(4_000.0, sr, f, 0.0);
            i += 1;
        }
        let _ = proc.process_block_in_place(&mut left, &mut right)?;
        if block >= 12 {
            let mut j = 0usize;
            while j < left.len() {
                let side = 0.5 * (left[j] - right[j]);
                high_side_energy += side * side;
                j += 1;
            }
        }
        block += 1;
    }

    assert!(high_side_energy > 40.0);
    Ok(())
}

#[test]
fn dynamic_focus_increases_mono_convergence_on_wide_bass() -> Result<(), BassMonoFocusError> {
    let sr = 48_000.0;
    let mut cfg = BassMonoFocusConfig::mastering_preset(sr)?;
    cfg.crossover_hz = 140.0;
    cfg.mono_amount = 0.2;
    cfg.dynamic_focus_depth = 0.9;
    cfg.side_threshold_db = -36.0;
    cfg.transient_preserve = 0.0;
    let mut proc = BassMonoFocusProcessor::try_new(cfg)?;

    let mut frame = 0usize;
    while frame < 16_000 {
        let l = 0.6 * make_sine_sample(65.0, sr, frame, 0.0);
        let r = 0.6 * make_sine_sample(65.0, sr, frame, PI * 0.5);
        let _ = proc.process_frame(l, r);
        frame += 1;
    }

    let tel = proc.telemetry();
    assert!(tel.effective_mono_amount > 0.65);
    assert!(tel.side_attenuation_db < -9.0);
    Ok(())
}

#[test]
fn sanitizes_non_finite_inputs_and_reports_length_mismatch() -> Result<(), BassMonoFocusError> {
    let cfg = BassMonoFocusConfig::mastering_preset(48_000.0)?;
    let mut proc = BassMonoFocusProcessor::try_new(cfg)?;

    let (l, r) = proc.process_frame(f64::NAN, f64::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());

    let mut buf_l = [0.0f64; 4];
    let mut buf_r = [0.0f64; 3];
    assert_eq!(
        proc.process_block_in_place(&mut buf_l, &mut buf_r),
        Err(BassMonoFocusError::BufferLengthMismatch)
    );
    Ok(())
}
