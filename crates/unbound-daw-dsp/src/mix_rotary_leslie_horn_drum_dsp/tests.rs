use super::{
    LeslieConfig, LeslieError, LeslieRotaryProcessor, RotorSpeedMode, exp_neg_approx, sin_turn,
};
use core::f32::consts::TAU;

fn make_processor() -> LeslieRotaryProcessor {
    match LeslieRotaryProcessor::new(LeslieConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            let _ = err.message();
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_params_with_chinese_errors() {
    let mut cfg = LeslieConfig::default();
    cfg.sample_rate = 1000.0;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidSampleRate)
    );
    assert!(LeslieError::InvalidSampleRate.message().contains("采样率"));

    let mut cfg = LeslieConfig::default();
    cfg.crossover_hz = 20_000.0;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidCrossoverFreq)
    );
    assert!(
        LeslieError::InvalidCrossoverFreq
            .message()
            .contains("分频频率")
    );

    let mut cfg = LeslieConfig::default();
    cfg.horn_fast_hz = 50.0;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidSpeedSetting)
    );

    let mut cfg = LeslieConfig::default();
    cfg.drum_accel_sec = 0.0;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidInertia)
    );

    let mut cfg = LeslieConfig::default();
    cfg.doppler_depth = 1.5;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidDopplerDepth)
    );

    let mut cfg = LeslieConfig::default();
    cfg.stereo_width = 3.0;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidStereoWidth)
    );

    let mut cfg = LeslieConfig::default();
    cfg.mix = -0.1;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidMix)
    );

    let mut cfg = LeslieConfig::default();
    cfg.drive = 0.0;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidDrive)
    );

    let mut cfg = LeslieConfig::default();
    cfg.horn_drum_balance = 1.2;
    assert_eq!(
        LeslieRotaryProcessor::new(cfg).err(),
        Some(LeslieError::InvalidHornDrumBalance)
    );
}

#[test]
fn trig_and_exp_approximations_stay_accurate() {
    assert!(sin_turn(0.0).abs() < 1.0e-5);
    assert!((sin_turn(0.25) - 1.0).abs() < 2.0e-4);
    assert!(sin_turn(0.5).abs() < 2.0e-4);
    assert!((sin_turn(0.75) + 1.0).abs() < 2.0e-4);
    assert!((exp_neg_approx(0.0) - 1.0).abs() < 1.0e-6);
    assert!((exp_neg_approx(1.0) - 0.367_879_45).abs() < 1.0e-4);
}

#[test]
fn dual_rotor_inertia_horn_accelerates_faster_than_drum() {
    let mut proc = make_processor();
    assert_eq!(proc.speed_mode(), RotorSpeedMode::Slow);
    let horn_start = proc.horn_hz();
    let drum_start = proc.drum_hz();

    proc.set_speed_mode(RotorSpeedMode::Fast);
    assert_eq!(proc.speed_mode(), RotorSpeedMode::Fast);

    for _ in 0..24_000 {
        let _ = proc.process_sample(0.1, 0.1);
    }

    let horn_progress = (proc.horn_hz() - horn_start) / (proc.config().horn_fast_hz - horn_start);
    let drum_progress = (proc.drum_hz() - drum_start) / (proc.config().drum_fast_hz - drum_start);
    assert!(horn_progress > drum_progress);
    assert!(horn_progress > 0.45);
    assert!(drum_progress < 0.25);
}

#[test]
fn brake_mode_decelerates_rotors_towards_zero() {
    let mut proc = make_processor();
    assert!(proc.set_manual_speeds(6.0, 4.0).is_ok());
    proc.reset();
    assert!((proc.horn_hz() - 6.0).abs() < 1.0e-4);
    assert!((proc.drum_hz() - 4.0).abs() < 1.0e-4);

    proc.set_speed_mode(RotorSpeedMode::Stop);
    for _ in 0..48_000 {
        let _ = proc.process_sample(0.0, 0.0);
    }
    assert!(proc.horn_hz() < 3.0);
    assert!(proc.drum_hz() < 3.8);
}

#[test]
fn doppler_and_stereo_width_produce_finite_stereo_spread() {
    let mut proc = make_processor();
    proc.set_speed_mode(RotorSpeedMode::Fast);
    let mut max_diff = 0.0_f32;
    let sr = proc.config().sample_rate;

    for i in 0..4096 {
        let x = 0.4 * sin_turn((i as f32) * 1200.0 / sr);
        let (l, r) = proc.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
        let diff = (l - r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 0.05);

    assert!(proc.set_stereo_width(0.0).is_ok());
    let (l, r) = proc.process_sample(0.25, 0.25);
    assert!((l - r).abs() < 1.0e-5);
}

#[test]
fn crossover_balance_separates_horn_and_drum_bands() {
    let mut cfg = LeslieConfig::default();
    cfg.doppler_depth = 0.0;
    cfg.am_depth = 0.0;
    cfg.drive = 0.5;
    cfg.horn_drum_balance = 1.0;
    let mut horn_only = match LeslieRotaryProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => loop {},
    };
    cfg.horn_drum_balance = 0.0;
    let mut drum_only = match LeslieRotaryProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => loop {},
    };

    let sr = cfg.sample_rate;
    let mut horn_low_energy = 0.0_f32;
    let mut drum_low_energy = 0.0_f32;
    let mut horn_high_energy = 0.0_f32;
    let mut drum_high_energy = 0.0_f32;

    for i in 0..2048 {
        let low_in = (TAU * 150.0 * (i as f32) / sr).sin() * 0.5;
        let (hl, _) = horn_only.process_sample(low_in, low_in);
        let (dl, _) = drum_only.process_sample(low_in, low_in);
        if i >= 512 {
            horn_low_energy += hl * hl;
            drum_low_energy += dl * dl;
        }
    }

    horn_only.reset();
    drum_only.reset();

    for i in 0..2048 {
        let high_in = (TAU * 4000.0 * (i as f32) / sr).sin() * 0.5;
        let (hl, _) = horn_only.process_sample(high_in, high_in);
        let (dl, _) = drum_only.process_sample(high_in, high_in);
        if i >= 512 {
            horn_high_energy += hl * hl;
            drum_high_energy += dl * dl;
        }
    }

    assert!(drum_low_energy > horn_low_energy * 20.0);
    assert!(horn_high_energy > drum_high_energy * 20.0);
}

#[test]
fn buffer_processing_and_dry_mix_work_as_expected() {
    let mut proc = make_processor();
    assert!(proc.set_mix(0.0).is_ok());

    let in_l = [0.2_f32, -0.4, 0.6, -0.1];
    let in_r = [-0.3_f32, 0.5, -0.2, 0.4];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];

    assert!(
        proc.process_buffer(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    for i in 0..4 {
        assert!((out_l[i] - in_l[i]).abs() < 1.0e-6);
        assert!((out_r[i] - in_r[i]).abs() < 1.0e-6);
    }

    let mut short_out = [0.0_f32; 2];
    assert_eq!(
        proc.process_buffer(&in_l, &in_r, &mut short_out, &mut out_r),
        Err(LeslieError::BufferLengthMismatch)
    );
}

#[test]
fn non_finite_inputs_are_sanitized() {
    let mut proc = make_processor();
    let (l, r) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(l.is_finite() && r.is_finite());
}
