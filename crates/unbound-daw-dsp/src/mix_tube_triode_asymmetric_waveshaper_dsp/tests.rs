use super::*;

fn dft_magnitude(signal: &[f64], bin: usize) -> f64 {
    let n = signal.len() as f64;
    let mut re = 0.0;
    let mut im = 0.0;
    for (idx, &sample) in signal.iter().enumerate() {
        let phase = 2.0 * PI * (bin as f64) * (idx as f64) / n;
        re += sample * phase.cos();
        im -= sample * phase.sin();
    }
    (re * re + im * im).sqrt() * (2.0 / n)
}

fn contains_ascii(text: &str) -> bool {
    text.bytes().any(|b| b.is_ascii_alphabetic())
}

#[test]
fn default_and_presets_validate() {
    assert!(TriodeShaperConfig::default().validate().is_ok());
    assert!(TriodeShaperConfig::warm_bus(44_100.0).validate().is_ok());
    assert!(
        TriodeShaperConfig::vocal_presence(48_000.0)
            .validate()
            .is_ok()
    );
    assert!(TriodeShaperConfig::drum_crunch(96_000.0).validate().is_ok());
}

#[test]
fn validation_rejects_out_of_range_and_uses_zh_messages() {
    let mut cfg = TriodeShaperConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = TriodeWaveshaperDsp::new(cfg).err();
    assert_eq!(err, Some(TriodeShaperError::InvalidSampleRate));

    let mut cfg = TriodeShaperConfig::default();
    cfg.drive_db = 48.0;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidDriveDb)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.bias_offset = f64::NAN;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidBiasOffset)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.bias_drift_amount = 1.5;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidBiasDriftAmount)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.bias_sag_ms = 1.0;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidBiasSagMs)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.asymmetry = -0.1;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidAsymmetry)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.dry_wet = 1.2;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidDryWet)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidOutputTrimDb)
    );

    let mut cfg = TriodeShaperConfig::default();
    cfg.dc_block_hz = 200.0;
    assert_eq!(
        TriodeWaveshaperDsp::new(cfg).err(),
        Some(TriodeShaperError::InvalidDcBlockHz)
    );

    let all_errors = [
        TriodeShaperError::InvalidSampleRate,
        TriodeShaperError::InvalidDriveDb,
        TriodeShaperError::InvalidBiasOffset,
        TriodeShaperError::InvalidBiasDriftAmount,
        TriodeShaperError::InvalidBiasSagMs,
        TriodeShaperError::InvalidAsymmetry,
        TriodeShaperError::InvalidDryWet,
        TriodeShaperError::InvalidOutputTrimDb,
        TriodeShaperError::InvalidDcBlockHz,
        TriodeShaperError::BufferLengthMismatch,
    ];
    for e in all_errors {
        let msg = e.message_zh();
        assert!(!msg.is_empty());
        assert!(!contains_ascii(
            &msg.replace("Hz", "").replace("dB", "").replace("ms", "")
        ));
    }
}

#[test]
fn silence_and_non_finite_inputs_stay_clean() {
    let mut dsp = match TriodeWaveshaperDsp::new(TriodeShaperConfig::default()) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    for _ in 0..256 {
        let y = dsp.process_sample(0.0);
        assert!(y.is_finite());
        assert!(y.abs() < 1e-12);
    }
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.25, -0.25];
    for &x in &bad {
        let y = dsp.process_sample(x);
        assert!(y.is_finite());
    }
}

#[test]
fn asymmetric_mode_introduces_even_second_harmonic() {
    let sr = 48_000.0;
    let n = 4096usize;
    let cycles = 32usize;
    let settle = 1024usize;

    let sym_cfg = TriodeShaperConfig {
        sample_rate_hz: sr,
        drive_db: 14.0,
        bias_offset: 0.0,
        bias_drift_amount: 0.0,
        asymmetry: 0.0,
        dry_wet: 1.0,
        output_trim_db: 0.0,
        oversampling_2x: true,
        dc_block_enabled: true,
        ..TriodeShaperConfig::default()
    };
    let asym_cfg = TriodeShaperConfig {
        bias_offset: 0.28,
        asymmetry: 0.75,
        ..sym_cfg
    };

    let sym_dsp = TriodeWaveshaperDsp::new(sym_cfg).ok();
    let asym_dsp = TriodeWaveshaperDsp::new(asym_cfg).ok();
    assert!(sym_dsp.is_some() && asym_dsp.is_some());
    let (Some(mut sym_dsp), Some(mut asym_dsp)) = (sym_dsp, asym_dsp) else {
        return;
    };

    let mut sym_out = vec![0.0; n];
    let mut asym_out = vec![0.0; n];
    for i in 0..(settle + n) {
        let phase = 2.0 * PI * (cycles as f64) * (i as f64) / (n as f64);
        let x = 0.65 * phase.sin();
        let ys = sym_dsp.process_sample(x);
        let ya = asym_dsp.process_sample(x);
        if i >= settle {
            sym_out[i - settle] = ys;
            asym_out[i - settle] = ya;
        }
    }

    let sym_h2 = dft_magnitude(&sym_out, cycles * 2);
    let asym_h2 = dft_magnitude(&asym_out, cycles * 2);
    let asym_h1 = dft_magnitude(&asym_out, cycles);

    assert!(sym_h2 < 1e-4, "sym_h2={sym_h2}");
    assert!(
        asym_h2 > sym_h2 * 100.0,
        "asym_h2={asym_h2}, sym_h2={sym_h2}"
    );
    assert!(asym_h2 / asym_h1 > 0.05, "h2/h1={}", asym_h2 / asym_h1);
}

#[test]
fn dynamic_bias_drift_shifts_and_recovers() {
    let cfg = TriodeShaperConfig {
        sample_rate_hz: 48_000.0,
        drive_db: 18.0,
        bias_offset: 0.15,
        bias_drift_amount: 0.8,
        bias_sag_ms: 20.0,
        asymmetry: 0.5,
        ..TriodeShaperConfig::default()
    };
    let Some(mut dsp) = TriodeWaveshaperDsp::new(cfg).ok() else {
        assert!(false, "初始化失败");
        return;
    };

    for i in 0..4000 {
        let phase = 2.0 * PI * 100.0 * (i as f64) / 48_000.0;
        let _ = dsp.process_sample(0.9 * phase.sin());
    }
    let shifted = dsp.telemetry().current_bias_shift;
    assert!(shifted < -0.05, "shifted={shifted}");

    for _ in 0..20_000 {
        let _ = dsp.process_sample(0.0);
    }
    let recovered = dsp.telemetry().current_bias_shift;
    assert!(
        recovered.abs() < shifted.abs() * 0.05,
        "recovered={recovered}, shifted={shifted}"
    );
}

#[test]
fn oversampling_2x_reduces_aliasing_energy() {
    let sr = 48_000.0;
    let n = 4096usize;
    let settle = 512usize;
    let fund_bin = 1280usize;

    let base_cfg = TriodeShaperConfig {
        sample_rate_hz: sr,
        drive_db: 24.0,
        bias_offset: 0.18,
        bias_drift_amount: 0.0,
        asymmetry: 0.65,
        dry_wet: 1.0,
        output_trim_db: 0.0,
        dc_block_enabled: true,
        oversampling_2x: false,
        ..TriodeShaperConfig::default()
    };
    let os_cfg = TriodeShaperConfig {
        oversampling_2x: true,
        ..base_cfg
    };
    let (Some(mut no_os), Some(mut with_os)) = (
        TriodeWaveshaperDsp::new(base_cfg).ok(),
        TriodeWaveshaperDsp::new(os_cfg).ok(),
    ) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut y_no_os = vec![0.0; n];
    let mut y_os = vec![0.0; n];
    for i in 0..(settle + n) {
        let phase = 2.0 * PI * (fund_bin as f64) * (i as f64) / (n as f64);
        let x = 0.8 * phase.sin();
        let a = no_os.process_sample(x);
        let b = with_os.process_sample(x);
        if i >= settle {
            y_no_os[i - settle] = a;
            y_os[i - settle] = b;
        }
    }

    let alias_bin = n - (fund_bin * 2);
    let alias_no_os = dft_magnitude(&y_no_os, alias_bin);
    let alias_os = dft_magnitude(&y_os, alias_bin);
    assert!(
        alias_os < alias_no_os * 0.75,
        "alias_os={alias_os}, alias_no_os={alias_no_os}"
    );
}

#[test]
fn dc_blocker_removes_offset() {
    let cfg = TriodeShaperConfig {
        sample_rate_hz: 48_000.0,
        drive_db: 18.0,
        bias_offset: 0.35,
        bias_drift_amount: 0.4,
        asymmetry: 0.8,
        dc_block_enabled: true,
        dc_block_hz: 30.0,
        ..TriodeShaperConfig::default()
    };
    let Some(mut dsp) = TriodeWaveshaperDsp::new(cfg).ok() else {
        assert!(false, "初始化失败");
        return;
    };
    let mut sum = 0.0;
    let count = 4096usize;
    for i in 0..(8192 + count) {
        let phase = 2.0 * PI * 220.0 * (i as f64) / 48_000.0;
        let y = dsp.process_sample(0.75 * phase.sin());
        if i >= 8192 {
            sum += y;
        }
    }
    let mean = sum / (count as f64);
    assert!(mean.abs() < 0.01, "mean={mean}");
}

#[test]
fn block_in_place_mismatch_and_reset_determinism() {
    let cfg = TriodeShaperConfig::default();
    let (Some(mut dsp_a), Some(mut dsp_b)) = (
        TriodeWaveshaperDsp::new(cfg).ok(),
        TriodeWaveshaperDsp::new(cfg).ok(),
    ) else {
        assert!(false, "初始化失败");
        return;
    };

    let input: Vec<f64> = (0..128)
        .map(|i| (2.0 * PI * 440.0 * (i as f64) / 48_000.0).sin() * 0.5)
        .collect();
    let mut output = vec![0.0; 128];
    let mut short_out = vec![0.0; 64];
    assert_eq!(
        dsp_a.process_block(&input, &mut short_out),
        Err(TriodeShaperError::BufferLengthMismatch)
    );
    assert!(dsp_a.process_block(&input, &mut output).is_ok());

    let mut inplace = input.clone();
    dsp_b.process_in_place(&mut inplace);
    assert_eq!(output, inplace);

    dsp_a.reset();
    let mut replay = vec![0.0; 128];
    assert!(dsp_a.process_block(&input, &mut replay).is_ok());
    assert_eq!(output, replay);
}
