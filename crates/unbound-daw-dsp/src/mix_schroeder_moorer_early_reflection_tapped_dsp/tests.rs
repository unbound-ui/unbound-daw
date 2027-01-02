use super::{
    EARLY_TAP_COUNT, EarlyReflectionMode, EarlyTapSpec, ReverbConfig, ReverbError, RoomPreset,
    SchroederMoorerReverb, StereoRoutingMode, TailTopology, abs_f64, db_to_linear_f64, exp_f64,
    ln_f64, sin_cos_f64, sqrt_f64,
};

#[test]
fn pure_core_math_accuracy() {
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-15);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-9);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-9);
    assert!(abs_f64(db_to_linear_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(db_to_linear_f64(-6.0205999) - 0.5) < 1.0e-4);
    let (s, c) = sin_cos_f64(core::f64::consts::FRAC_PI_6);
    assert!(abs_f64(s - 0.5) < 1.0e-6);
    assert!(abs_f64(c - sqrt_f64(3.0) * 0.5) < 1.0e-6);
}

#[test]
fn all_presets_construct_and_validate() {
    let presets = [
        RoomPreset::SmallVocalBooth,
        RoomPreset::StudioLiveRoom,
        RoomPreset::WoodenChamber,
        RoomPreset::ConcertHall,
        RoomPreset::Cathedral,
        RoomPreset::PlateHybrid,
    ];
    let rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
    for preset in presets {
        for rate in rates {
            let result = SchroederMoorerReverb::from_preset(preset, rate);
            assert!(result.is_ok());
            if let Ok(reverb) = result {
                assert!(reverb.config().validate().is_ok());
                assert!(reverb.estimate_rt60_at_hz(1_000.0) > 0.05);
            }
        }
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let base = match ReverbConfig::from_preset(RoomPreset::StudioLiveRoom, 48_000.0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };

    let mut bad_rate = base;
    bad_rate.sample_rate_hz = 1_000.0;
    assert_eq!(bad_rate.validate(), Err(ReverbError::InvalidSampleRate));
    assert!(
        ReverbError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_rt60 = base;
    bad_rt60.decay_time_sec = 0.01;
    assert_eq!(bad_rt60.validate(), Err(ReverbError::InvalidDecayTimeSec));
    assert!(
        ReverbError::InvalidDecayTimeSec
            .message_zh()
            .contains("衰减时间")
    );

    let mut bad_damp = base;
    bad_damp.damping_cutoff_hz = f64::NAN;
    assert_eq!(
        bad_damp.validate(),
        Err(ReverbError::InvalidDampingCutoffHz)
    );
    assert!(
        ReverbError::InvalidDampingCutoffHz
            .message_zh()
            .contains("阻尼")
    );

    let mut bad_cut = base;
    bad_cut.low_cut_hz = 1_200.0;
    bad_cut.high_cut_hz = 1_000.0;
    assert_eq!(bad_cut.validate(), Err(ReverbError::InvalidHighCutHz));
    assert!(ReverbError::InvalidHighCutHz.message_zh().contains("高切"));

    let mut bad_mix = base;
    bad_mix.wet_mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(ReverbError::InvalidMix));
    assert!(ReverbError::InvalidMix.message_zh().contains("干湿比"));
}

#[test]
fn impulse_response_has_early_and_decaying_tail() {
    let mut cfg = match ReverbConfig::from_preset(RoomPreset::StudioLiveRoom, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.pre_delay_ms = 0.0;
    cfg.wet_mix = 1.0;
    cfg.decay_time_sec = 1.2;

    let mut reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut early_energy = 0.0_f64;
    let mut mid_energy = 0.0_f64;
    let mut late_energy = 0.0_f64;

    let total_frames = 38_400_usize;
    let mut i = 0;
    while i < total_frames {
        let imp = if i == 0 { 1.0_f32 } else { 0.0_f32 };
        let (ol, or) = reverb.process_sample(imp, imp);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        let e = (ol as f64) * (ol as f64) + (or as f64) * (or as f64);
        if i >= 64 && i < 2_400 {
            early_energy += e;
        } else if i >= 4_800 && i < 14_400 {
            mid_energy += e;
        } else if i >= 24_000 {
            late_energy += e;
        }
        i += 1;
    }

    assert!(early_energy > 1.0e-4);
    assert!(mid_energy > 1.0e-5);
    assert!(mid_energy > late_energy);
    assert!(reverb.telemetry().processed_frames == total_frames as u64);
}

#[test]
fn damping_lowers_high_frequency_rt60() {
    let mut cfg = match ReverbConfig::from_preset(RoomPreset::ConcertHall, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.damping_cutoff_hz = 2_200.0;
    let reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let rt_low = reverb.estimate_rt60_at_hz(200.0);
    let rt_high = reverb.estimate_rt60_at_hz(8_000.0);
    assert!(rt_low > rt_high);
}

#[test]
fn pre_delay_delays_wet_onset() {
    let mut cfg = match ReverbConfig::from_preset(RoomPreset::StudioLiveRoom, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.pre_delay_ms = 20.0;
    cfg.wet_mix = 1.0;

    let mut reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut i = 0;
    while i < 800 {
        let imp = if i == 0 { 1.0_f32 } else { 0.0_f32 };
        let (ol, or) = reverb.process_sample(imp, imp);
        assert!(abs_f64(ol as f64) < 1.0e-6);
        assert!(abs_f64(or as f64) < 1.0e-6);
        i += 1;
    }

    let mut max_after = 0.0_f64;
    while i < 2_500 {
        let (ol, or) = reverb.process_sample(0.0, 0.0);
        let m = abs_f64(ol as f64) + abs_f64(or as f64);
        if m > max_after {
            max_after = m;
        }
        i += 1;
    }
    assert!(max_after > 1.0e-3);
}

#[test]
fn bypass_and_reset_behavior() {
    let mut cfg = match ReverbConfig::from_preset(RoomPreset::WoodenChamber, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.bypass = true;
    cfg.output_gain_db = 0.0;

    let mut reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (ol, or) = reverb.process_sample(0.35, -0.25);
    assert!(abs_f64(ol as f64 - 0.35) < 1.0e-5);
    assert!(abs_f64(or as f64 + 0.25) < 1.0e-5);

    reverb.reset();
    let t = reverb.telemetry();
    assert_eq!(t.processed_frames, 0);
    assert_eq!(t.sanitized_sample_count, 0);
}

#[test]
fn block_in_place_and_interleaved_match() {
    let cfg = match ReverbConfig::from_preset(RoomPreset::StudioLiveRoom, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let in_l = [0.5_f32, -0.2, 0.1, 0.0, -0.4, 0.3, 0.05, -0.1];
    let in_r = [-0.3_f32, 0.4, -0.05, 0.2, 0.15, -0.25, 0.0, 0.35];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    assert!(
        reverb
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    reverb.reset();
    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert!(reverb.process_in_place(&mut ip_l, &mut ip_r).is_ok());

    reverb.reset();
    let mut inter_in = [0.0_f32; 16];
    let mut inter_out = [0.0_f32; 16];
    let mut i = 0;
    while i < 8 {
        inter_in[i * 2] = in_l[i];
        inter_in[i * 2 + 1] = in_r[i];
        i += 1;
    }
    assert!(
        reverb
            .process_interleaved(&inter_in, &mut inter_out)
            .is_ok()
    );

    i = 0;
    while i < 8 {
        assert!(abs_f64((out_l[i] - ip_l[i]) as f64) < 1.0e-7);
        assert!(abs_f64((out_r[i] - ip_r[i]) as f64) < 1.0e-7);
        assert!(abs_f64((out_l[i] - inter_out[i * 2]) as f64) < 1.0e-7);
        assert!(abs_f64((out_r[i] - inter_out[i * 2 + 1]) as f64) < 1.0e-7);
        i += 1;
    }
}

#[test]
fn non_finite_input_sanitization_and_strict_mode() {
    let mut cfg = match ReverbConfig::from_preset(RoomPreset::StudioLiveRoom, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.strict_finite_input = false;
    let mut reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (ol, or) = reverb.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(reverb.telemetry().sanitized_sample_count, 2);

    cfg.strict_finite_input = true;
    assert!(reverb.update_config(cfg).is_ok());
    let mut out_l = [0.0_f32; 2];
    let mut out_r = [0.0_f32; 2];
    let res = reverb.process_block(&[0.0, f32::NAN], &[0.0, 0.0], &mut out_l, &mut out_r);
    assert_eq!(res, Err(ReverbError::NonFiniteInputSample));
}

#[test]
fn custom_early_taps_and_freeze_mode() {
    let mut cfg = match ReverbConfig::from_preset(RoomPreset::PlateHybrid, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.tail_topology = TailTopology::Dense8Comb4Allpass;
    cfg.early_mode = EarlyReflectionMode::WideStereo;
    cfg.stereo_routing = StereoRoutingMode::MidSideTail;
    cfg.wet_mix = 1.0;

    let mut reverb = match SchroederMoorerReverb::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut taps = [EarlyTapSpec {
        delay_ms: 10.0,
        gain_l: 0.25,
        gain_r: 0.25,
        pan: 0.0,
        polarity_invert: false,
    }; EARLY_TAP_COUNT];
    let mut i = 0;
    while i < EARLY_TAP_COUNT {
        taps[i].delay_ms = 3.0 + (i as f64) * 4.0;
        i += 1;
    }
    assert!(reverb.set_custom_early_taps(&taps).is_ok());
    assert!(abs_f64(reverb.early_taps()[0].delay_ms - 3.0) < 1.0e-9);

    let mut bad_taps = taps;
    bad_taps[0].delay_ms = 500.0;
    assert_eq!(
        reverb.set_custom_early_taps(&bad_taps),
        Err(ReverbError::InvalidTapDelayMs)
    );

    let mut j = 0;
    while j < 400 {
        let s = if j < 64 { 0.35_f32 } else { 0.0_f32 };
        let _ = reverb.process_sample(s, -s);
        j += 1;
    }

    cfg.freeze = true;
    assert!(reverb.update_config(cfg).is_ok());
    let mut energy = 0.0_f64;
    j = 0;
    while j < 4_800 {
        let (ol, or) = reverb.process_sample(0.0, 0.0);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        energy += (ol as f64) * (ol as f64) + (or as f64) * (or as f64);
        j += 1;
    }
    assert!(energy > 1.0e-4);
}
