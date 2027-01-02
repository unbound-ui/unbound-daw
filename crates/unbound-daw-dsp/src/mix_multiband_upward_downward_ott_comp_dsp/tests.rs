use super::*;

#[test]
fn test_math_helpers_accuracy() {
    assert!(abs_f32(db_to_lin(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_lin(-6.0206) - 0.5) < 1.0e-3);
    assert!(abs_f32(lin_to_db(1.0)) < 1.0e-4);
    assert!(abs_f32(lin_to_db(0.5) + 6.0206) < 1.0e-2);
    assert!(abs_f32(sqrt_f32(9.0) - 3.0) < 1.0e-5);
    assert!(abs_f32(sqrt_f32(0.0)) < 1.0e-6);
    assert!(abs_f32(sqrt_f32(-4.0)) < 1.0e-6);
    assert!(abs_f32(lin_to_db(0.0) - MIN_DB_FLOOR) < 1.0e-4);
    assert!((tan_f64(core::f64::consts::FRAC_PI_4) - 1.0).abs() < 1.0e-9);
}

#[test]
fn test_validation_and_chinese_errors() {
    let sr_err = OttConfig::from_preset(OttPreset::ClassicOtt, 4000.0);
    assert_eq!(sr_err, Err(OttError::InvalidSampleRate));
    if let Err(err) = sr_err {
        assert!(err.message_zh().contains("采样率"));
    }

    let mut cfg = match OttConfig::from_preset(OttPreset::ClassicOtt, 48000.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    cfg.crossover = CrossoverConfig::new(4000.0, 2000.0);
    assert_eq!(cfg.validate(), Err(OttError::InvalidCrossoverFrequency));

    cfg.crossover = CrossoverConfig::new(100.0, 2500.0);
    cfg.bands[0].down_ratio = 0.5;
    assert_eq!(cfg.validate(), Err(OttError::InvalidRatio));

    cfg.bands[0].down_ratio = 4.0;
    cfg.bands[0].attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(OttError::InvalidTimeConstant));

    cfg.bands[0].attack_ms = 10.0;
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(OttError::InvalidParameterRange));

    if let Ok(mut proc_inst) = OttProcessor::from_preset(OttPreset::ClassicOtt, 48000.0) {
        assert_eq!(
            proc_inst.set_band_config(3, OttBandConfig::classic_low()),
            Err(OttError::InvalidBandIndex)
        );
        let mut l = [0.0f32; 4];
        let mut r = [0.0f32; 3];
        assert_eq!(
            proc_inst.process_block(&mut l, &mut r),
            Err(OttError::InvalidChannelLayout)
        );
        let mut odd = [0.0f32; 3];
        assert_eq!(
            proc_inst.process_interleaved(&mut odd),
            Err(OttError::InvalidChannelLayout)
        );
    } else {
        assert!(false);
    }
}

#[test]
fn test_upward_and_downward_gain_curve() {
    let band = OttBandConfig::classic_mid();

    let (down_loud, up_loud, net_loud) = compute_band_gain_db(&band, -4.0, 1.0, 1.0);
    assert!(down_loud < -10.0);
    assert_eq!(up_loud, 0.0);
    assert!(net_loud < -10.0);

    let (down_mid, up_mid, net_mid) = compute_band_gain_db(&band, -28.0, 1.0, 1.0);
    assert_eq!(down_mid, 0.0);
    assert_eq!(up_mid, 0.0);
    assert_eq!(net_mid, 0.0);

    let (down_quiet, up_quiet, net_quiet) = compute_band_gain_db(&band, -52.0, 1.0, 1.0);
    assert_eq!(down_quiet, 0.0);
    assert!(up_quiet > 8.0);
    assert!(up_quiet <= band.max_upward_boost_db);
    assert!(net_quiet > 8.0);

    let (_, up_silence, _) = compute_band_gain_db(&band, -90.0, 1.0, 1.0);
    assert_eq!(up_silence, 0.0);
}

#[test]
fn test_crossover_flatness_with_zero_compression() {
    let mut cfg = match OttConfig::from_preset(OttPreset::ClassicOtt, 48000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.upward_amount = 0.0;
    cfg.downward_amount = 0.0;
    cfg.soft_clip_enabled = false;
    cfg.depth = 1.0;

    let mut proc_inst = match OttProcessor::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let test_freqs = [80.0f64, 500.0, 2500.0, 8000.0];
    let sr = 48000.0f64;
    let total = 4800usize;
    let measure_start = 2400usize;

    for freq in test_freqs {
        proc_inst.reset();
        let mut in_sq = 0.0f64;
        let mut out_sq = 0.0f64;
        for n in 0..total {
            let phase = 2.0 * core::f64::consts::PI * freq * (n as f64) / sr;
            let s = (0.25 * sin_reduced_test(phase)) as f32;
            let (ol, _) = proc_inst.process_frame(s, s);
            if n >= measure_start {
                in_sq += (s as f64) * (s as f64);
                out_sq += (ol as f64) * (ol as f64);
            }
        }
        let ratio_db = 10.0 * ln_f64(out_sq / in_sq) * INV_LN10_F64;
        assert!(ratio_db.abs() < 0.75);
    }
}

#[test]
fn test_ott_boosts_quiet_and_tames_loud() {
    let mut proc_quiet = match OttProcessor::from_preset(OttPreset::ClassicOtt, 48000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc_loud = match OttProcessor::from_preset(OttPreset::ClassicOtt, 48000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let sr = 48000.0f64;
    let frames = 9600usize;
    let start = 4800usize;

    let mut q_in_sq = 0.0f64;
    let mut q_out_sq = 0.0f64;
    let mut l_in_sq = 0.0f64;
    let mut l_out_sq = 0.0f64;

    for n in 0..frames {
        let phase = 2.0 * core::f64::consts::PI * 1000.0 * (n as f64) / sr;
        let carrier = sin_reduced_test(phase) as f32;
        let sq = 0.004 * carrier;
        let sl = 0.7 * carrier;
        let (oq, _) = proc_quiet.process_frame(sq, sq);
        let (ol, _) = proc_loud.process_frame(sl, sl);
        if n >= start {
            q_in_sq += (sq as f64) * (sq as f64);
            q_out_sq += (oq as f64) * (oq as f64);
            l_in_sq += (sl as f64) * (sl as f64);
            l_out_sq += (ol as f64) * (ol as f64);
        }
    }

    assert!(q_out_sq > q_in_sq * 2.0);
    assert!(l_out_sq < l_in_sq * 0.5);
}

#[test]
fn test_bypass_solo_mute_and_sanitize() {
    let mut proc_inst = match OttProcessor::from_preset(OttPreset::VocalPresence, 48000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    if let Ok(mut cfg) = OttConfig::from_preset(OttPreset::VocalPresence, 48000.0) {
        cfg.bypass = true;
        assert!(proc_inst.set_config(cfg).is_ok());
        let (ol, or) = proc_inst.process_frame(0.35, -0.25);
        assert_eq!(ol, 0.35);
        assert_eq!(or, -0.25);

        let (sl, sr) = proc_inst.process_frame(f32::NAN, f32::INFINITY);
        assert_eq!(sl, 0.0);
        assert_eq!(sr, 0.0);
        assert_eq!(proc_inst.meter_snapshot().sanitized_non_finite_count, 2);

        cfg.bypass = false;
        cfg.depth = 1.0;
        cfg.bands[0].mute = true;
        cfg.bands[1].mute = true;
        cfg.bands[2].mute = true;
        assert!(proc_inst.set_config(cfg).is_ok());
        let (ml, mr) = proc_inst.process_frame(0.5, 0.5);
        assert_eq!(ml, 0.0);
        assert_eq!(mr, 0.0);

        cfg.bands[1].solo = true;
        assert!(proc_inst.set_config(cfg).is_ok());
        let (sol_l, _) = proc_inst.process_frame(0.5, 0.5);
        assert!(sol_l.is_finite());
    } else {
        assert!(false);
    }
}

#[test]
fn test_interleaved_and_fingerprint_determinism() {
    let mut p1 = match OttProcessor::from_preset(OttPreset::DrumBusPunch, 44100.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p2 = match OttProcessor::from_preset(OttPreset::DrumBusPunch, 44100.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf1 = [0.2f32, -0.2, 0.4, -0.4, 0.05, -0.05, 0.1, -0.1];
    let mut buf2 = buf1;
    let s1 = p1.process_interleaved(&mut buf1);
    let s2 = p2.process_interleaved(&mut buf2);
    assert!(s1.is_ok() && s2.is_ok());
    assert_eq!(buf1, buf2);
    assert_eq!(p1.state_fingerprint(), p2.state_fingerprint());
    assert_eq!(p1.meter_snapshot().processed_frames, 4);

    p1.reset();
    assert_eq!(p1.meter_snapshot().processed_frames, 0);
}

#[test]
fn test_presets_and_soft_clip() {
    let presets = [
        OttPreset::ClassicOtt,
        OttPreset::SubtleGlue,
        OttPreset::VocalPresence,
        OttPreset::DrumBusPunch,
    ];
    for preset in presets {
        let cfg = OttConfig::from_preset(preset, 48000.0);
        assert!(cfg.is_ok());
    }
    let clipped = soft_clip(4.0, 0.9);
    assert!(clipped > 0.0 && clipped <= 0.9);
    let neg_clipped = soft_clip(-4.0, 0.9);
    assert!(neg_clipped < 0.0 && neg_clipped >= -0.9);
}

fn sin_reduced_test(mut phase: f64) -> f64 {
    let two_pi = 2.0 * core::f64::consts::PI;
    while phase > two_pi {
        phase -= two_pi;
    }
    while phase < 0.0 {
        phase += two_pi;
    }
    let sign = if phase > core::f64::consts::PI {
        phase -= core::f64::consts::PI;
        -1.0
    } else {
        1.0
    };
    sign * sin_reduced_f64(phase)
}
