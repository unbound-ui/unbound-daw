use super::{
    LeslieRotarySpeakerProcessor, LinkwitzRiley4, RotarySpeakerConfig, RotarySpeakerError,
    RotorSpeedMode, TubePreamp, abs_f64, cos_f64, db_to_linear, exp_f64, sin_f64, tan_f64,
    tanh_f64,
};

fn make_processor(cfg: RotarySpeakerConfig) -> LeslieRotarySpeakerProcessor {
    match LeslieRotarySpeakerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message());
            loop {}
        }
    }
}

#[test]
fn pure_core_math_accuracy() {
    let pi = core::f64::consts::PI;
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(pi * 0.5) - 1.0) < 1.0e-10);
    assert!(abs_f64(sin_f64(-pi * 0.5) + 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(pi) + 1.0) < 1.0e-10);
    assert!(abs_f64(tan_f64(pi * 0.25) - 1.0) < 1.0e-9);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-8);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(20.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(-20.0) + 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(-6.020599913) - 0.5) < 1.0e-5);
}

#[test]
fn config_validation_rejects_out_of_range_parameters() {
    let base = RotarySpeakerConfig::default();
    assert_eq!(base.validate(), Ok(()));

    let mut cfg = base;
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidSampleRate));

    cfg = base;
    cfg.sample_rate_hz = 16_000.0;
    cfg.crossover_hz = 7_800.0;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidCrossoverHz));

    cfg = base;
    cfg.horn_slow_hz = 8.0;
    cfg.horn_fast_hz = 6.0;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidRotorSpeedHz));

    cfg = base;
    cfg.drum_accel_sec = 0.0;
    assert_eq!(
        cfg.validate(),
        Err(RotarySpeakerError::InvalidInertiaSeconds)
    );

    cfg = base;
    cfg.horn_mic_angle_deg = 200.0;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidMicAngleDeg));

    cfg = base;
    cfg.mic_spread = 1.2;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidMicSpread));

    cfg = base;
    cfg.doppler_depth = -0.1;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidDopplerDepth));

    cfg = base;
    cfg.horn_am_depth = 0.99;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidAmDepth));

    cfg = base;
    cfg.horn_balance_db = 24.0;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidBalanceDb));

    cfg = base;
    cfg.tube_drive = 1.5;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidTubeDrive));

    cfg = base;
    cfg.tube_bias = 0.8;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidTubeBias));

    cfg = base;
    cfg.dry_wet_mix = -0.2;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidMix));

    cfg = base;
    cfg.output_gain_db = 30.0;
    assert_eq!(cfg.validate(), Err(RotarySpeakerError::InvalidOutputGainDb));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let variants = [
        RotarySpeakerError::InvalidSampleRate,
        RotarySpeakerError::InvalidCrossoverHz,
        RotarySpeakerError::InvalidRotorSpeedHz,
        RotarySpeakerError::InvalidInertiaSeconds,
        RotarySpeakerError::InvalidMicAngleDeg,
        RotarySpeakerError::InvalidMicSpread,
        RotarySpeakerError::InvalidDopplerDepth,
        RotarySpeakerError::InvalidAmDepth,
        RotarySpeakerError::InvalidBalanceDb,
        RotarySpeakerError::InvalidTubeDrive,
        RotarySpeakerError::InvalidTubeBias,
        RotarySpeakerError::InvalidMix,
        RotarySpeakerError::InvalidOutputGainDb,
        RotarySpeakerError::BufferLengthMismatch,
    ];
    for err in variants {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        let formatted = format!("{err}");
        assert_eq!(formatted, msg);
    }
}

#[test]
fn linkwitz_riley_800hz_crossover_separates_bands() {
    let sr = 48_000.0;
    let mut xover = LinkwitzRiley4::new(800.0, sr);
    let mut low_e = 0.0;
    let mut high_e = 0.0;
    for i in 0..4800 {
        let x = sin_f64(core::f64::consts::TAU * 100.0 * (i as f64) / sr);
        let (l, h) = xover.split(x);
        if i >= 2400 {
            low_e += l * l;
            high_e += h * h;
        }
    }
    assert!(low_e > high_e * 1000.0);

    xover.reset();
    let mut low_e_hi = 0.0;
    let mut high_e_hi = 0.0;
    for i in 0..4800 {
        let x = sin_f64(core::f64::consts::TAU * 4_000.0 * (i as f64) / sr);
        let (l, h) = xover.split(x);
        if i >= 2400 {
            low_e_hi += l * l;
            high_e_hi += h * h;
        }
    }
    assert!(high_e_hi > low_e_hi * 1000.0);
}

#[test]
fn horn_and_drum_have_independent_inertia_acceleration() {
    let mut proc = make_processor(RotarySpeakerConfig::default());
    assert_eq!(proc.speed_mode(), RotorSpeedMode::Slow);
    let horn_start = proc.horn_speed_hz();
    let drum_start = proc.drum_speed_hz();
    proc.set_speed_mode(RotorSpeedMode::Fast);

    for _ in 0..24_000 {
        let _ = proc.process_sample(0.0, 0.0);
    }

    let horn_progress = (proc.horn_speed_hz() - horn_start) / (6.8 - horn_start);
    let drum_progress = (proc.drum_speed_hz() - drum_start) / (5.9 - drum_start);
    assert!(horn_progress > 0.35);
    assert!(drum_progress < 0.25);
    assert!(horn_progress > drum_progress * 2.0);

    proc.snap_rotors_to_target();
    assert!(abs_f64(proc.horn_speed_hz() - 6.8) < 1.0e-9);
    assert!(abs_f64(proc.drum_speed_hz() - 5.9) < 1.0e-9);

    proc.set_speed_mode(RotorSpeedMode::Stop);
    for _ in 0..24_000 {
        let _ = proc.process_sample(0.0, 0.0);
    }
    assert!(proc.horn_speed_hz() < proc.drum_speed_hz());
    assert!(proc.horn_speed_hz() > 0.5);

    for _ in 0..960_000 {
        let _ = proc.process_sample(0.0, 0.0);
    }
    assert!(proc.horn_speed_hz() < 0.01);
    assert!(proc.drum_speed_hz() < 0.1);
}

#[test]
fn stereo_dual_mic_produces_doppler_and_am_stereo_width() {
    let mut cfg = RotarySpeakerConfig::default();
    cfg.tube_drive = 0.0;
    cfg.mic_spread = 1.0;
    cfg.doppler_depth = 1.0;
    cfg.horn_am_depth = 0.5;
    let mut proc = make_processor(cfg);
    proc.set_speed_mode(RotorSpeedMode::Fast);
    proc.snap_rotors_to_target();

    let sr = cfg.sample_rate_hz;
    let mut side_energy = 0.0;
    let mut max_abs = 0.0;
    for i in 0..24_000 {
        let x = 0.5 * sin_f64(core::f64::consts::TAU * 1_600.0 * (i as f64) / sr);
        let (l, r) = proc.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
        let diff = l - r;
        side_energy += diff * diff;
        if abs_f64(l) > max_abs {
            max_abs = abs_f64(l);
        }
        if abs_f64(r) > max_abs {
            max_abs = abs_f64(r);
        }
    }
    assert!(side_energy > 10.0);
    assert!(max_abs > 0.1 && max_abs < 2.0);
}

#[test]
fn tube_preamp_saturates_and_blocks_dc() {
    let sr = 48_000.0;
    let mut clean = TubePreamp::new(0.0, 0.15, sr);
    assert!(abs_f64(clean.process(0.42) - 0.42) < 1.0e-12);

    let mut hot = TubePreamp::new(0.85, 0.25, sr);
    let mut sum = 0.0;
    let mut max_out = 0.0;
    for i in 0..48_000 {
        let x = 0.8 * sin_f64(core::f64::consts::TAU * 220.0 * (i as f64) / sr);
        let y = hot.process(x);
        assert!(y.is_finite());
        if i >= 24_000 {
            sum += y;
        }
        if abs_f64(y) > max_out {
            max_out = abs_f64(y);
        }
    }
    let dc_avg = sum / 24_000.0;
    assert!(abs_f64(dc_avg) < 0.02);
    assert!(max_out > 0.2 && max_out < 1.3);
}

#[test]
fn dry_bypass_and_buffer_length_checks() {
    let mut cfg = RotarySpeakerConfig::default();
    cfg.dry_wet_mix = 0.0;
    cfg.output_gain_db = 0.0;
    let mut proc = make_processor(cfg);
    let (l, r) = proc.process_sample(0.25, -0.5);
    assert!(abs_f64(l - 0.25) < 1.0e-12);
    assert!(abs_f64(r + 0.5) < 1.0e-12);

    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 3];
    assert_eq!(
        proc.process_block(&[0.0; 4], &[0.0; 4], &mut out_l, &mut out_r),
        Err(RotarySpeakerError::BufferLengthMismatch)
    );
    assert_eq!(
        proc.process_mono_to_stereo(&[0.0; 4], &mut out_l, &mut out_r),
        Err(RotarySpeakerError::BufferLengthMismatch)
    );
}

#[test]
fn reset_and_update_config_are_deterministic() {
    let mut proc = make_processor(RotarySpeakerConfig::default());
    let in_buf = [0.1, -0.2, 0.35, -0.4, 0.2, 0.0, -0.1, 0.25];
    let mut out_l1 = [0.0; 8];
    let mut out_r1 = [0.0; 8];
    let mut out_l2 = [0.0; 8];
    let mut out_r2 = [0.0; 8];
    assert_eq!(
        proc.process_mono_to_stereo(&in_buf, &mut out_l1, &mut out_r1),
        Ok(())
    );
    proc.reset();
    assert_eq!(
        proc.process_mono_to_stereo(&in_buf, &mut out_l2, &mut out_r2),
        Ok(())
    );
    for i in 0..8 {
        assert!(abs_f64(out_l1[i] - out_l2[i]) < 1.0e-15);
        assert!(abs_f64(out_r1[i] - out_r2[i]) < 1.0e-15);
    }

    let mut cfg = *proc.config();
    cfg.sample_rate_hz = 384_000.0;
    cfg.crossover_hz = 900.0;
    assert_eq!(proc.update_config(cfg), Ok(()));
    assert!(proc.horn_phase_rad() >= 0.0);
    assert!(proc.drum_phase_rad() >= 0.0);
    for i in 0..64 {
        let x = 0.3 * sin_f64(core::f64::consts::TAU * 1_000.0 * (i as f64) / 384_000.0);
        let (l, r) = proc.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
    }
}

#[test]
fn minimum_sample_rate_8khz_is_stable() {
    let mut cfg = RotarySpeakerConfig::default();
    cfg.sample_rate_hz = 8_000.0;
    cfg.crossover_hz = 800.0;
    let mut proc = make_processor(cfg);
    proc.set_speed_mode(RotorSpeedMode::Fast);
    for i in 0..2048 {
        let x = 0.4 * sin_f64(core::f64::consts::TAU * 440.0 * (i as f64) / 8_000.0);
        let (l, r) = proc.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
    }
}
