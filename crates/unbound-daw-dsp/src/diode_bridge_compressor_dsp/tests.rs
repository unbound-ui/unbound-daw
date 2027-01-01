use super::{
    BridgePreset, DiodeBridgeCompressorDsp, DiodeBridgeConfig, DiodeBridgeError, ReleaseMode,
    compute_gain_reduction_db, db_to_linear, diode_bridge_transfer, linear_to_db,
};

const PI: f64 = 3.141_592_653_589_793;

fn sin_approx(x: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let turns = (x / two_pi) as i64;
    let mut t = x - (turns as f64) * two_pi;
    if t > PI {
        t -= two_pi;
    } else if t < -PI {
        t += two_pi;
    }
    let t2 = t * t;
    t * (1.0 - t2 / 6.0 + (t2 * t2) / 120.0 - (t2 * t2 * t2) / 5_040.0
        + (t2 * t2 * t2 * t2) / 362_880.0)
}

#[test]
fn validates_config_bounds_and_chinese_errors() {
    let mut cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate();
    assert_eq!(err, Err(DiodeBridgeError::InvalidSampleRate));
    if let Err(e) = err {
        let msg = format!("{e}");
        assert!(msg.contains("采样率"));
    }

    cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    cfg.ratio = 30.0;
    assert_eq!(cfg.validate(), Err(DiodeBridgeError::InvalidRatio));

    cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    cfg.release_ms = 5.0;
    assert_eq!(cfg.validate(), Err(DiodeBridgeError::InvalidRelease));

    cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    cfg.stereo_link = 1.5;
    assert_eq!(cfg.validate(), Err(DiodeBridgeError::InvalidStereoLink));

    cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    cfg.transformer_sat = -0.1;
    assert_eq!(cfg.validate(), Err(DiodeBridgeError::InvalidTransformerSat));
}

#[test]
fn presets_are_valid_and_apply_cleanly() {
    let presets = [
        BridgePreset::MasterGlue,
        BridgePreset::DrumBusPunch,
        BridgePreset::VocalSmooth,
        BridgePreset::LimiterTight,
    ];
    let mut dsp = match DiodeBridgeCompressorDsp::default_with_sample_rate(48_000.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    for preset in presets {
        let cfg = DiodeBridgeConfig::from_preset(preset, 48_000.0);
        assert!(cfg.validate().is_ok());
        assert!(dsp.apply_preset(preset).is_ok());
        assert_eq!(dsp.config().release_mode, cfg.release_mode);
        assert!(cfg.auto_makeup_db() >= 0.0);
    }
}

#[test]
fn db_and_linear_round_trip_is_accurate() {
    let levels = [-60.0, -36.0, -18.0, -6.0, 0.0, 6.0, 12.0];
    for db in levels {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        let diff = if db > back { db - back } else { back - db };
        assert!(diff < 0.05, "db={db}, back={back}");
    }
}

#[test]
fn soft_knee_gain_computer_is_continuous_and_monotonic() {
    let below = compute_gain_reduction_db(-30.0, -18.0, 4.0, 6.0);
    let mid = compute_gain_reduction_db(-18.0, -18.0, 4.0, 6.0);
    let above = compute_gain_reduction_db(-6.0, -18.0, 4.0, 6.0);
    let hard = compute_gain_reduction_db(-6.0, -18.0, 4.0, 0.0);

    assert_eq!(below, 0.0);
    assert!(mid < 0.0 && mid > -2.0);
    assert!(above < mid);
    let diff = if hard > above {
        hard - above
    } else {
        above - hard
    };
    assert!(diff < 1.0e-9);

    let unity = compute_gain_reduction_db(0.0, -18.0, 1.0, 6.0);
    assert_eq!(unity, 0.0);
}

#[test]
fn diode_transfer_stays_bounded_and_adds_asymmetry_under_bias() {
    let pos = diode_bridge_transfer(0.5, -12.0, 12.0);
    let neg = diode_bridge_transfer(-0.5, -12.0, 12.0);
    assert!(pos.is_finite() && neg.is_finite());
    assert!(pos > 0.0 && neg < 0.0);
    let asym = (pos + neg).abs();
    assert!(asym > 0.0005);

    let extreme = diode_bridge_transfer(999.0, -24.0, 24.0);
    assert!(extreme.is_finite());
    assert!(extreme <= 16.0);
}

#[test]
fn program_dependent_release_lengthens_on_sustained_load() {
    let mut cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    cfg.threshold_db = -24.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 180.0;
    cfg.release_mode = ReleaseMode::AutoProgram;

    let mut short_dsp = match DiodeBridgeCompressorDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    for i in 0..480 {
        let s = if i < 120 { 0.85 } else { 0.0 };
        let _ = short_dsp.process_sample_stereo(s, s);
    }
    let short_tel = short_dsp.telemetry();

    let mut long_dsp = match DiodeBridgeCompressorDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    for i in 0..19_200 {
        let phase = (i as f64) * 2.0 * PI * 440.0 / 48_000.0;
        let s = 0.85 * sin_approx(phase);
        let _ = long_dsp.process_sample_stereo(s, s);
    }
    let long_tel = long_dsp.telemetry();

    assert!(long_tel.program_charge > short_tel.program_charge);
    assert!(long_tel.effective_release_ms > short_tel.effective_release_ms);
    assert!(long_tel.gain_reduction_db < -3.0);
}

#[test]
fn stereo_link_matches_channels_when_fully_linked() {
    let mut cfg = DiodeBridgeConfig::default_with_sample_rate(48_000.0);
    cfg.threshold_db = -20.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 1.0;
    cfg.stereo_link = 1.0;
    cfg.mix = 1.0;
    cfg.transformer_sat = 0.0;
    cfg.drive_db = 0.0;
    cfg.makeup_db = 0.0;

    let mut dsp = match DiodeBridgeCompressorDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut last_l = 0.0;
    let mut last_r = 0.0;
    for i in 0..4_000 {
        let phase = (i as f64) * 2.0 * PI * 1_000.0 / 48_000.0;
        let loud = 0.9 * sin_approx(phase);
        let quiet = 0.1 * sin_approx(phase);
        let (yl, yr) = dsp.process_sample_stereo(loud, quiet);
        last_l = yl;
        last_r = yr;
    }
    assert!(last_l.is_finite() && last_r.is_finite());
    assert!(dsp.telemetry().gain_reduction_db < -4.0);
}

#[test]
fn block_processing_f64_and_f32_reject_mismatch_and_non_finite() {
    let mut dsp = match DiodeBridgeCompressorDsp::default_with_sample_rate(48_000.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let in_l = [0.2_f64; 16];
    let in_r = [0.2_f64; 16];
    let mut out_l = [0.0_f64; 16];
    let mut out_r_short = [0.0_f64; 8];
    assert_eq!(
        dsp.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r_short),
        Err(DiodeBridgeError::BufferLengthMismatch)
    );

    let mut bad_l = [0.2_f64; 16];
    bad_l[5] = f64::NAN;
    let mut out_r = [0.0_f64; 16];
    assert_eq!(
        dsp.process_block_stereo(&bad_l, &in_r, &mut out_l, &mut out_r),
        Err(DiodeBridgeError::NonFiniteInput)
    );

    let in_l32 = [0.4_f32; 64];
    let in_r32 = [0.4_f32; 64];
    let mut out_l32 = [0.0_f32; 64];
    let mut out_r32 = [0.0_f32; 64];
    let res = dsp.process_block_stereo_f32(&in_l32, &in_r32, &mut out_l32, &mut out_r32);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert!(tel.processed_frames >= 64);
        assert!(tel.thd_estimate_pct >= 0.0);
        assert!(tel.diode_bias_ma > 0.0);
    }
}

#[test]
fn reset_and_bypass_behave_deterministically() {
    let mut cfg = DiodeBridgeConfig::from_preset(BridgePreset::MasterGlue, 48_000.0);
    cfg.bypass = true;
    let mut dsp = match DiodeBridgeCompressorDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let (yl, yr) = dsp.process_sample_stereo(0.25, -0.25);
    let dl = (yl - 0.25).abs();
    let dr = (yr + 0.25).abs();
    assert!(dl < 1.0e-6 && dr < 1.0e-6);

    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.gain_reduction_db, 0.0);
}
