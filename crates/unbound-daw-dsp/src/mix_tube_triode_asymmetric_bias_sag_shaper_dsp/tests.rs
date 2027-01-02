use super::{
    TriodeBiasSagParams, TriodeBiasSagProcessor, TriodeDspError, TriodeTelemetry, TriodeTubeModel,
    core_pi, sanitize_f32,
};

fn is_clean_finite(x: f32) -> bool {
    x.is_finite() && (x == 0.0 || x.abs() >= f32::MIN_POSITIVE)
}

fn wrap_pi(mut x: f32) -> f32 {
    let pi = core_pi();
    let tau = 2.0 * pi;
    while x > pi {
        x -= tau;
    }
    while x < -pi {
        x += tau;
    }
    x
}

fn sin_f32(x: f32) -> f32 {
    let r = wrap_pi(x);
    let r2 = r * r;
    r * (1.0 - r2 * (1.0 / 6.0 - r2 * (1.0 / 120.0 - r2 * (1.0 / 5040.0 - r2 / 362_880.0))))
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + core_pi() * 0.5)
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x;
    if g < 1.0 {
        g = 1.0;
    }
    for _ in 0..12 {
        g = 0.5 * (g + x / g);
    }
    g
}

fn harmonic_magnitude(samples: &[f32], freq_hz: f32, sample_rate_hz: f32, harmonic: u32) -> f32 {
    let n = samples.len();
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    let w = 2.0 * core_pi() * freq_hz * (harmonic as f32) / sample_rate_hz;
    for (i, &s) in samples.iter().enumerate() {
        let phase = w * (i as f32);
        re += s * cos_f32(phase);
        im -= s * sin_f32(phase);
    }
    let scale = 2.0 / (n as f32);
    sqrt_f32(re * re + im * im) * scale
}

#[test]
fn preset_validation_accepts_all_models() {
    let models = [
        TriodeTubeModel::Ecc83HighGain,
        TriodeTubeModel::Ecc82Warm,
        TriodeTubeModel::Octal6Sn7,
        TriodeTubeModel::Custom,
    ];
    for model in models {
        let params = TriodeBiasSagParams::preset(model, 48_000.0);
        assert!(params.is_ok());
        let proc_res = TriodeBiasSagProcessor::from_model(model, 48_000.0);
        assert!(proc_res.is_ok());
    }
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let base = match TriodeBiasSagParams::preset(TriodeTubeModel::Ecc83HighGain, 48_000.0) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(TriodeDspError::InvalidSampleRate));
    assert!(!TriodeDspError::InvalidSampleRate.message().is_empty());

    let mut bad_drive = base;
    bad_drive.drive_db = 99.0;
    assert_eq!(bad_drive.validate(), Err(TriodeDspError::InvalidDriveDb));

    let mut bad_bias = base;
    bad_bias.bias_offset = -1.2;
    assert_eq!(bad_bias.validate(), Err(TriodeDspError::InvalidBiasOffset));

    let mut bad_os = base;
    bad_os.oversample_factor = 3;
    assert_eq!(
        bad_os.validate(),
        Err(TriodeDspError::InvalidOversampleFactor)
    );

    let mut bad_mix = base;
    bad_mix.mix = f32::NAN;
    assert_eq!(bad_mix.validate(), Err(TriodeDspError::InvalidMix));

    let mut bad_sag = base;
    bad_sag.sag_depth = 1.5;
    assert_eq!(bad_sag.validate(), Err(TriodeDspError::InvalidSagDepth));
}

#[test]
fn sanitize_cleans_nan_inf_and_subnormals() {
    assert_eq!(sanitize_f32(f32::NAN), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::MIN_POSITIVE * 0.25), 0.0);
    assert_eq!(sanitize_f32(0.5), 0.5);
    assert_eq!(sanitize_f32(-0.25), -0.25);
}

#[test]
fn asymmetric_bias_creates_even_harmonic_content() {
    let mut sym_params = match TriodeBiasSagParams::preset(TriodeTubeModel::Ecc83HighGain, 48_000.0)
    {
        Ok(p) => p,
        Err(_) => return,
    };
    sym_params.drive_db = 14.0;
    sym_params.bias_offset = 0.0;
    sym_params.asymmetry = 0.0;
    sym_params.grid_conduction = 0.0;
    sym_params.sag_depth = 0.0;
    sym_params.oversample_factor = 2;

    let mut asym_params = sym_params;
    asym_params.bias_offset = 0.32;
    asym_params.asymmetry = 0.85;
    asym_params.grid_conduction = 0.65;

    let mut proc_sym = match TriodeBiasSagProcessor::new(sym_params) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut proc_asym = match TriodeBiasSagProcessor::new(asym_params) {
        Ok(p) => p,
        Err(_) => return,
    };

    let freq = 200.0_f32;
    let sr = 48_000.0_f32;
    let warmup = 2400;
    let capture = 2400;
    let mut buf_sym = [0.0_f32; 2400];
    let mut buf_asym = [0.0_f32; 2400];

    for i in 0..(warmup + capture) {
        let s = 0.45 * sin_f32(2.0 * core_pi() * freq * (i as f32) / sr);
        let y_sym = proc_sym.process_sample(s);
        let y_asym = proc_asym.process_sample(s);
        assert!(is_clean_finite(y_sym));
        assert!(is_clean_finite(y_asym));
        if i >= warmup {
            buf_sym[i - warmup] = y_sym;
            buf_asym[i - warmup] = y_asym;
        }
    }

    let h2_sym = harmonic_magnitude(&buf_sym, freq, sr, 2);
    let h2_asym = harmonic_magnitude(&buf_asym, freq, sr, 2);
    assert!(h2_asym > h2_sym * 1.25);
}

#[test]
fn power_supply_sag_droops_and_recovers() {
    let mut params = match TriodeBiasSagParams::preset(TriodeTubeModel::Ecc83HighGain, 48_000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    params.sag_depth = 0.85;
    params.sag_attack_ms = 4.0;
    params.sag_release_ms = 40.0;
    params.drive_db = 16.0;

    let mut proc_unit = match TriodeBiasSagProcessor::new(params) {
        Ok(p) => p,
        Err(_) => return,
    };

    let idle_tel = proc_unit.telemetry();
    assert!((idle_tel.b_plus_ratio - 1.0).abs() < 1e-5);

    for i in 0..4800 {
        let s = 0.65 * sin_f32(2.0 * core_pi() * 120.0 * (i as f32) / 48_000.0);
        let _ = proc_unit.process_sample(s);
    }

    let loaded_tel = proc_unit.telemetry();
    assert!(loaded_tel.b_plus_ratio < 0.90);
    assert!(loaded_tel.sag_db < -0.5);

    for _ in 0..16_000 {
        let _ = proc_unit.process_sample(0.0);
    }

    let recovered_tel = proc_unit.telemetry();
    assert!(recovered_tel.b_plus_ratio > loaded_tel.b_plus_ratio);
    assert!(recovered_tel.b_plus_ratio > 0.97);
}

#[test]
fn stereo_block_rejects_mismatched_lengths_and_links_rail() {
    let mut proc_unit =
        match TriodeBiasSagProcessor::from_model(TriodeTubeModel::Octal6Sn7, 48_000.0) {
            Ok(p) => p,
            Err(_) => return,
        };
    let mut l_short = [0.0_f32; 8];
    let mut r_long = [0.0_f32; 16];
    let res = proc_unit.process_block_stereo(&mut l_short, &mut r_long);
    assert_eq!(res, Err(TriodeDspError::BufferLengthMismatch));

    let mut l = [0.0_f32; 512];
    let mut r = [0.0_f32; 512];
    for i in 0..512 {
        l[i] = 0.5 * sin_f32(2.0 * core_pi() * 440.0 * (i as f32) / 48_000.0);
        r[i] = -l[i];
    }
    assert!(proc_unit.process_block_stereo(&mut l, &mut r).is_ok());
    for i in 0..512 {
        assert!(is_clean_finite(l[i]));
        assert!(is_clean_finite(r[i]));
    }
    let tel = proc_unit.telemetry();
    assert!(tel.b_plus_ratio <= 1.0 && tel.b_plus_ratio >= 0.42);
}

#[test]
fn dc_blocker_attenuates_residual_offset() {
    let mut params = match TriodeBiasSagParams::preset(TriodeTubeModel::Ecc83HighGain, 48_000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    params.bias_offset = 0.45;
    params.asymmetry = 0.90;
    params.drive_db = 15.0;
    params.dc_block_hz = 25.0;

    let mut proc_unit = match TriodeBiasSagProcessor::new(params) {
        Ok(p) => p,
        Err(_) => return,
    };

    for i in 0..24_000 {
        let s = 0.5 * sin_f32(2.0 * core_pi() * 100.0 * (i as f32) / 48_000.0);
        let y = proc_unit.process_sample(s);
        assert!(is_clean_finite(y));
    }

    let mut sum = 0.0_f32;
    let count = 4800;
    for i in 0..count {
        let s = 0.5 * sin_f32(2.0 * core_pi() * 100.0 * (i as f32) / 48_000.0);
        sum += proc_unit.process_sample(s);
    }
    let mean = sum / (count as f32);
    assert!(mean.abs() < 0.02);
}

#[test]
fn reset_and_zero_telemetry_restore_clean_state() {
    let mut proc_unit =
        match TriodeBiasSagProcessor::from_model(TriodeTubeModel::Ecc82Warm, 44_100.0) {
            Ok(p) => p,
            Err(_) => return,
        };
    for i in 0..1024 {
        let _ = proc_unit.process_sample(0.4 * sin_f32(0.05 * (i as f32)));
    }
    assert!(proc_unit.telemetry().output_peak > 0.0);
    proc_unit.clear_peaks();
    assert_eq!(proc_unit.telemetry().output_peak, 0.0);
    proc_unit.reset();
    let zero = TriodeTelemetry::zeroed();
    assert_eq!(proc_unit.telemetry().b_plus_ratio, zero.b_plus_ratio);
    assert_eq!(proc_unit.telemetry().cathode_shift, zero.cathode_shift);
}

#[test]
fn dry_mix_zero_passes_input_untouched() {
    let mut params = match TriodeBiasSagParams::preset(TriodeTubeModel::Ecc82Warm, 48_000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    params.mix = 0.0;
    params.drive_db = 24.0;
    let mut proc_unit = match TriodeBiasSagProcessor::new(params) {
        Ok(p) => p,
        Err(_) => return,
    };
    let inputs = [-0.8_f32, -0.1, 0.0, 0.25, 0.75, f32::NAN];
    let expected = [-0.8_f32, -0.1, 0.0, 0.25, 0.75, 0.0];
    for (x, exp_y) in inputs.iter().zip(expected.iter()) {
        let y = proc_unit.process_sample(*x);
        assert!((y - *exp_y).abs() < 1e-6);
    }
}

#[test]
fn oversample_factors_one_two_four_are_deterministic_and_finite() {
    for os in [1_u8, 2, 4] {
        let mut params = match TriodeBiasSagParams::preset(TriodeTubeModel::Ecc83HighGain, 48_000.0)
        {
            Ok(p) => p,
            Err(_) => return,
        };
        params.oversample_factor = os;
        let mut a = match TriodeBiasSagProcessor::new(params) {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut b = match TriodeBiasSagProcessor::new(params) {
            Ok(p) => p,
            Err(_) => return,
        };
        for i in 0..256 {
            let x = 0.55 * sin_f32(2.0 * core_pi() * 1_000.0 * (i as f32) / 48_000.0);
            let ya = a.process_sample(x);
            let yb = b.process_sample(x);
            assert!(is_clean_finite(ya));
            assert_eq!(ya.to_bits(), yb.to_bits());
        }
    }
}

#[test]
fn non_finite_inputs_do_not_poison_processor_state() {
    let mut proc_unit =
        match TriodeBiasSagProcessor::from_model(TriodeTubeModel::Ecc83HighGain, 48_000.0) {
            Ok(p) => p,
            Err(_) => return,
        };
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.2, -0.2, 0.0];
    for x in bad {
        let y = proc_unit.process_sample(x);
        assert!(is_clean_finite(y));
    }
    let tel = proc_unit.telemetry();
    assert!(is_clean_finite(tel.b_plus_ratio));
    assert!(is_clean_finite(tel.cathode_shift));
    assert!(is_clean_finite(tel.dc_offset_estimate));
}
