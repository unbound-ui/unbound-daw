use super::{
    BbdChipProfile, BbdChorusConfig, BbdChorusDsp, BbdChorusError, LfoWaveform, StereoMode,
    cos_rad, exp_neg, sin_rad, sqrt_pos, tanh_approx,
};

#[test]
fn config_validation_rejects_invalid_fields_with_zh_messages() {
    let mut cfg = BbdChorusConfig::default();

    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidSampleRate));
    assert!(
        BbdChorusError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = BbdChorusConfig::default();
    cfg.stage_count = 32;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidStageCount));
    assert!(
        BbdChorusError::InvalidStageCount
            .message_zh()
            .contains("斗链级数")
    );

    cfg = BbdChorusConfig::default();
    cfg.clock_min_hz = 70000.0;
    cfg.clock_max_hz = 30000.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidClockRange));
    assert!(
        BbdChorusError::InvalidClockRange
            .message_zh()
            .contains("时钟频率")
    );

    cfg = BbdChorusConfig::default();
    cfg.lfo_rate_hz = 0.001;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidLfoRate));

    cfg = BbdChorusConfig::default();
    cfg.lfo_depth = 1.5;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidLfoDepth));

    cfg = BbdChorusConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidFeedback));

    cfg = BbdChorusConfig::default();
    cfg.wet_mix = -0.1;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidWetMix));

    cfg = BbdChorusConfig::default();
    cfg.anti_alias_cutoff_hz = 100.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidCutoff));

    cfg = BbdChorusConfig::default();
    cfg.compander_amount = f64::NAN;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidCompanderAmount));

    cfg = BbdChorusConfig::default();
    cfg.alias_amount = 1.2;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidAliasAmount));

    cfg = BbdChorusConfig::default();
    cfg.noise_floor = 0.2;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidNoiseFloor));

    cfg = BbdChorusConfig::default();
    cfg.stereo_phase_deg = 270.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidStereoPhase));

    cfg = BbdChorusConfig::default();
    cfg.warmth_drive = -0.2;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidWarmthDrive));
}

#[test]
fn chip_profiles_are_valid_and_match_stage_counts() {
    let profiles = [
        (BbdChipProfile::Mn3007, 1024),
        (BbdChipProfile::Mn3207, 1024),
        (BbdChipProfile::Mn3005, 4096),
        (BbdChipProfile::Sad1024, 512),
    ];
    for (profile, target_stages) in profiles {
        assert_eq!(profile.stage_count(), target_stages);
        assert!(!profile.label_zh().is_empty());
        let dsp = BbdChorusDsp::from_profile(profile, 48000.0);
        assert!(dsp.is_ok());
        if let Ok(instance) = dsp {
            assert_eq!(instance.telemetry().active_stages, target_stages);
        }
    }
}

#[test]
fn dry_mix_passes_input_signal_unchanged() {
    let mut cfg = BbdChorusConfig::default();
    cfg.wet_mix = 0.0;
    let Ok(mut dsp) = BbdChorusDsp::new(cfg) else {
        assert!(false, "初始化 BbdChorusDsp 失败");
        return;
    };
    let inputs = [0.0f32, 0.25, -0.5, 0.75, -0.125];
    for x in inputs {
        let (ol, or) = dsp.process_sample(x, -x);
        assert!((ol - x).abs() < 1e-6);
        assert!((or + x).abs() < 1e-6);
    }
}

#[test]
fn delay_time_matches_bbd_stage_clock_formula() {
    let mut cfg = BbdChorusConfig::default();
    cfg.stage_count = 1024;
    cfg.clock_min_hz = 20000.0;
    cfg.clock_max_hz = 20000.0;
    cfg.lfo_depth = 0.0;
    let Ok(mut dsp) = BbdChorusDsp::new(cfg) else {
        assert!(false, "初始化 BbdChorusDsp 失败");
        return;
    };
    let _ = dsp.process_sample(0.0, 0.0);
    let (cl, cr) = dsp.current_clock_hz();
    let (dl, dr) = dsp.current_delay_ms();
    let target_ms = 1024.0 / (2.0 * 20000.0) * 1000.0;
    assert!((cl - 20000.0).abs() < 1.0);
    assert!((cr - 20000.0).abs() < 1.0);
    assert!((dl - target_ms).abs() < 0.05);
    assert!((dr - target_ms).abs() < 0.05);
}

#[test]
fn lfo_sweeps_clock_frequency_within_configured_bounds() {
    let mut cfg = BbdChorusConfig::default();
    cfg.clock_min_hz = 14000.0;
    cfg.clock_max_hz = 56000.0;
    cfg.lfo_rate_hz = 4.0;
    cfg.lfo_depth = 1.0;
    cfg.lfo_waveform = LfoWaveform::AsymmetricSine;
    let Ok(mut dsp) = BbdChorusDsp::new(cfg) else {
        assert!(false, "初始化 BbdChorusDsp 失败");
        return;
    };
    let mut min_seen = f32::MAX;
    let mut max_seen = f32::MIN;
    let mut i = 0usize;
    while i < 12000 {
        let _ = dsp.process_sample(0.1, 0.1);
        let (cl, _) = dsp.current_clock_hz();
        if cl < min_seen {
            min_seen = cl;
        }
        if cl > max_seen {
            max_seen = cl;
        }
        i += 1;
    }
    assert!(min_seen >= 13999.0);
    assert!(max_seen <= 56001.0);
    assert!(max_seen - min_seen > 35000.0);
}

#[test]
fn clock_alias_mode_differs_measurably_from_interpolated_mode() {
    let mut cfg_clean = BbdChipProfile::Sad1024.default_config(48000.0);
    cfg_clean.alias_amount = 0.0;
    cfg_clean.noise_floor = 0.0;
    cfg_clean.wet_mix = 1.0;
    cfg_clean.feedback = 0.0;
    cfg_clean.track_clock_filter = false;
    cfg_clean.clock_min_hz = 10000.0;
    cfg_clean.clock_max_hz = 10000.0;

    let mut cfg_alias = cfg_clean;
    cfg_alias.alias_amount = 1.0;

    let (Ok(mut dsp_clean), Ok(mut dsp_alias)) =
        (BbdChorusDsp::new(cfg_clean), BbdChorusDsp::new(cfg_alias))
    else {
        assert!(false, "初始化对照 BbdChorusDsp 失败");
        return;
    };

    let mut diff_energy = 0.0f64;
    let mut i = 0usize;
    while i < 4096 {
        let sig = sin_rad(2.0 * 3.141592653589793 * 3100.0 * (i as f64) / 48000.0) as f32 * 0.6;
        let (cl, _) = dsp_clean.process_sample(sig, sig);
        let (al, _) = dsp_alias.process_sample(sig, sig);
        let d = (cl - al) as f64;
        diff_energy += d * d;
        i += 1;
    }
    assert!(diff_energy > 0.01);
}

#[test]
fn stereo_modes_behave_as_designed() {
    let mut cfg_mono = BbdChorusConfig::default();
    cfg_mono.stereo_mode = StereoMode::MonoSum;
    cfg_mono.noise_floor = 0.0;
    cfg_mono.wet_mix = 1.0;

    let mut cfg_dim = BbdChorusConfig::default();
    cfg_dim.stereo_mode = StereoMode::Dimension;
    cfg_dim.noise_floor = 0.0;
    cfg_dim.wet_mix = 1.0;

    let (Ok(mut dsp_mono), Ok(mut dsp_dim)) =
        (BbdChorusDsp::new(cfg_mono), BbdChorusDsp::new(cfg_dim))
    else {
        assert!(false, "初始化立体声 BbdChorusDsp 失败");
        return;
    };

    let mut mono_max_diff = 0.0f32;
    let mut dim_max_diff = 0.0f32;
    let mut i = 0usize;
    while i < 3000 {
        let x = sin_rad(2.0 * 3.141592653589793 * 440.0 * (i as f64) / 48000.0) as f32 * 0.5;
        let (ml, mr) = dsp_mono.process_sample(x, x);
        let (dl, dr) = dsp_dim.process_sample(x, x);
        let md = (ml - mr).abs();
        let dd = (dl - dr).abs();
        if md > mono_max_diff {
            mono_max_diff = md;
        }
        if dd > dim_max_diff {
            dim_max_diff = dd;
        }
        i += 1;
    }
    assert!(mono_max_diff < 1e-6);
    assert!(dim_max_diff > 0.01);
}

#[test]
fn high_feedback_and_non_finite_inputs_stay_bounded_and_finite() {
    let mut cfg = BbdChorusConfig::default();
    cfg.feedback = 0.95;
    cfg.warmth_drive = 1.0;
    cfg.wet_mix = 0.8;
    let Ok(mut dsp) = BbdChorusDsp::new(cfg) else {
        assert!(false, "初始化高反馈 BbdChorusDsp 失败");
        return;
    };

    let mut i = 0usize;
    while i < 10000 {
        let (il, ir) = match i {
            100 => (f32::NAN, f32::INFINITY),
            101 => (f32::NEG_INFINITY, 12.0),
            _ => (0.9, -0.9),
        };
        let (ol, or) = dsp.process_sample(il, ir);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        assert!(ol.abs() <= 2.0);
        assert!(or.abs() <= 2.0);
        i += 1;
    }
    let tel = dsp.telemetry();
    assert!(tel.peak_output.is_finite());
    assert!(tel.delay_left_ms > 0.0);
    assert!(tel.compander_gain_left.is_finite());
}

#[test]
fn reset_and_process_block_are_deterministic() {
    let cfg = BbdChipProfile::Mn3007.default_config(48000.0);
    let Ok(mut dsp) = BbdChorusDsp::new(cfg) else {
        assert!(false, "初始化确定性测试 BbdChorusDsp 失败");
        return;
    };
    let mut l1 = [0.0f32; 256];
    let mut r1 = [0.0f32; 256];
    let mut i = 0usize;
    while i < 256 {
        let v = (i as f32 / 256.0) * 0.6 - 0.3;
        l1[i] = v;
        r1[i] = -v;
        i += 1;
    }
    let mut l2 = l1;
    let mut r2 = r1;

    dsp.process_block(&mut l1, &mut r1);
    dsp.reset();
    dsp.process_block(&mut l2, &mut r2);

    let mut j = 0usize;
    while j < 256 {
        assert_eq!(l1[j], l2[j]);
        assert_eq!(r1[j], r2[j]);
        j += 1;
    }
}

#[test]
fn math_helpers_are_accurate_and_stable() {
    assert!((sin_rad(0.0)).abs() < 1e-6);
    assert!((cos_rad(0.0) - 1.0).abs() < 1e-6);
    assert!((sin_rad(1.5707963267948966) - 1.0).abs() < 1e-4);
    assert!((cos_rad(3.141592653589793) + 1.0).abs() < 1e-4);
    assert!((exp_neg(0.0) - 1.0).abs() < 1e-6);
    assert!(exp_neg(1.0) > 0.3 && exp_neg(1.0) < 0.42);
    assert!((tanh_approx(0.0)).abs() < 1e-6);
    assert!(tanh_approx(5.0) > 0.99 && tanh_approx(5.0) <= 1.0);
    assert!((sqrt_pos(9.0) - 3.0).abs() < 1e-6);
    assert_eq!(sqrt_pos(-1.0), 0.0);
}
