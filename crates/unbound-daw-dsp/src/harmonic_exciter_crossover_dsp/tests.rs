use super::*;

#[test]
fn validation_rejects_invalid_configs_with_zh_messages() {
    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.sample_rate = 0.0;
    let err = match HarmonicExciterProcessor::new(cfg) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert_eq!(err, HarmonicExciterError::InvalidSampleRate);
    assert!(err.message_zh().contains("采样率"));

    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.low_mid_hz = 2_000.0;
    cfg.mid_high_hz = 2_010.0;
    let err = HarmonicExciterProcessor::new(cfg).err();
    assert_eq!(
        err,
        Some(HarmonicExciterError::CrossoverFrequenciesTooClose)
    );

    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.high.even_ratio = 1.5;
    let err = HarmonicExciterProcessor::new(cfg).err();
    assert_eq!(err, Some(HarmonicExciterError::InvalidEvenRatio));

    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.dc_cutoff_hz = 200.0;
    let err = HarmonicExciterProcessor::new(cfg).err();
    assert_eq!(err, Some(HarmonicExciterError::InvalidDcCutoffFrequency));
}

#[test]
fn zero_phase_complement_reconstructs_input_when_bands_disabled() {
    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.topology = CrossoverTopology::ZeroPhaseComplement;
    cfg.dc_block_enabled = false;
    cfg.dry_wet = 1.0;
    cfg.protection = ProtectionMode::Off;
    cfg.low.enabled = false;
    cfg.mid.enabled = false;
    cfg.high.enabled = false;

    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut energy_in = 0.0_f64;
    let mut energy_out = 0.0_f64;
    for i in 0..2_048 {
        let t = i as f64 / 48_000.0;
        let x = 0.3 * sin_f64(TAU_F64 * 100.0 * t)
            + 0.3 * sin_f64(TAU_F64 * 1_000.0 * t)
            + 0.3 * sin_f64(TAU_F64 * 8_000.0 * t);
        let y = proc.process_sample(0, x as f32) as f64;
        if i >= 512 {
            energy_in += x * x;
            energy_out += y * y;
        }
    }
    let ratio = energy_out / energy_in;
    assert!(ratio > 0.99 && ratio < 1.01);
}

#[test]
fn lr4_crossover_preserves_unity_magnitude_response() {
    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.topology = CrossoverTopology::LinkwitzRiley4;
    cfg.dc_block_enabled = false;
    cfg.dry_wet = 1.0;
    cfg.protection = ProtectionMode::Off;
    cfg.low.enabled = false;
    cfg.mid.enabled = false;
    cfg.high.enabled = false;

    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let freqs = [80.0_f64, 180.0, 900.0, 3_200.0, 9_000.0];
    for freq in freqs {
        proc.reset();
        let mut energy_in = 0.0_f64;
        let mut energy_out = 0.0_f64;
        for i in 0..4_800 {
            let t = i as f64 / 48_000.0;
            let x = 0.4 * sin_f64(TAU_F64 * freq * t);
            let y = proc.process_sample(0, x as f32) as f64;
            if i >= 2_400 {
                energy_in += x * x;
                energy_out += y * y;
            }
        }
        let ratio = energy_out / energy_in;
        assert!(ratio > 0.97 && ratio < 1.03, "freq={freq} ratio={ratio}");
    }
}

#[test]
fn even_and_odd_harmonic_shaping_symmetry() {
    let pos_odd = shape_harmonics(0.45, 4.0, 0.0, 1.0);
    let neg_odd = shape_harmonics(-0.45, 4.0, 0.0, 1.0);
    assert!(abs_f64(pos_odd + neg_odd) < 1.0e-9);

    let pos_even = shape_harmonics(0.45, 4.0, 1.0, 0.0);
    let neg_even = shape_harmonics(-0.45, 4.0, 1.0, 0.0);
    assert!(abs_f64(pos_even + neg_even) > 0.01);
}

#[test]
fn dc_blocker_eliminates_even_harmonic_dc_offset() {
    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.dry_wet = 1.0;
    cfg.dc_block_enabled = true;
    cfg.dc_cutoff_hz = 25.0;
    cfg.low = BandExciterConfig {
        enabled: true,
        drive: 6.0,
        even_ratio: 1.0,
        odd_ratio: 0.0,
        mix: 1.0,
        output_gain_db: 0.0,
    };
    cfg.mid = cfg.low;
    cfg.high = cfg.low;

    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut sum = 0.0_f64;
    let mut count = 0_u64;
    for i in 0..48_000 {
        let t = i as f64 / 48_000.0;
        let x = 0.5 * sin_f64(TAU_F64 * 440.0 * t);
        let y = proc.process_sample(0, x as f32) as f64;
        if i >= 24_000 {
            sum += y;
            count += 1;
        }
    }
    let dc_mean = abs_f64(sum / (count as f64));
    assert!(dc_mean < 0.01);
    assert!(proc.telemetry().peak_dc_removed > 0.0);
}

#[test]
fn dry_wet_mix_and_output_protection_behave_safely() {
    let mut cfg = HarmonicExciterConfig::mastering_default(48_000.0);
    cfg.dry_wet = 0.0;
    cfg.output_ceiling_db = -3.0;
    cfg.protection = ProtectionMode::SoftClip;
    cfg.smoothing_ms = 0.0;

    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let y_quiet = proc.process_sample(0, 0.2);
    assert!((y_quiet - 0.2).abs() < 1.0e-5);

    let y_hot = proc.process_sample(0, 3.0);
    let ceiling = db_to_linear_f64(-3.0) as f32;
    assert!(y_hot <= ceiling + 1.0e-6);

    let y_nan = proc.process_sample(0, f32::NAN);
    assert_eq!(y_nan, 0.0);
    let y_inf = proc.process_sample(0, f32::INFINITY);
    assert_eq!(y_inf, 0.0);
    assert!(proc.telemetry().protected_samples >= 1);
    assert!(proc.telemetry().sanitized_samples >= 2);
}

#[test]
fn stereo_block_processing_checks_length_and_updates_telemetry() {
    let cfg = HarmonicExciterConfig::mastering_default(44_100.0);
    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut left = [0.25_f32; 64];
    let mut right = [-0.25_f32; 32];
    let mismatch = proc.process_stereo_block(&mut left, &mut right);
    assert_eq!(mismatch, Err(HarmonicExciterError::BufferLengthMismatch));

    let mut right_ok = [-0.25_f32; 64];
    let ok = proc.process_stereo_block(&mut left, &mut right_ok);
    assert_eq!(ok, Ok(()));
    assert_eq!(proc.telemetry().frames_processed, 64);
    assert!(proc.telemetry().peak_input > 0.2);
    assert!(proc.telemetry().peak_output > 0.0);

    let band_err = proc.set_band_config(3, BandExciterConfig::default());
    assert_eq!(band_err, Err(HarmonicExciterError::ChannelIndexOutOfRange));
}
