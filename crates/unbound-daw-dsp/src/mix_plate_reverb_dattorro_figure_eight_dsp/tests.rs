use super::{DattorroPlateReverb, PlateConfig, PlateError};

fn energy_of(slice: &[f32]) -> f32 {
    let mut sum = 0.0_f32;
    for &s in slice {
        sum += s * s;
    }
    sum
}

#[test]
fn presets_and_validation_work() {
    let classic = PlateConfig::dattorro_classic(48000.0);
    assert!(classic.validate().is_ok());

    let tight = PlateConfig::tight_plate(44100.0);
    assert!(tight.validate().is_ok());

    let lush = PlateConfig::lush_hall_plate(96000.0);
    assert!(lush.validate().is_ok());

    let mut bad = classic;
    bad.sample_rate_hz = 1000.0;
    assert_eq!(bad.validate(), Err(PlateError::InvalidSampleRate));
    assert!(PlateError::InvalidSampleRate.message().contains("采样率"));

    bad = classic;
    bad.pre_delay_ms = 250.0;
    assert_eq!(bad.validate(), Err(PlateError::InvalidPreDelayMs));

    bad = classic;
    bad.bandwidth = 1.5;
    assert_eq!(bad.validate(), Err(PlateError::InvalidBandwidth));

    bad = classic;
    bad.damping = 1.0;
    assert_eq!(bad.validate(), Err(PlateError::InvalidDamping));

    bad = classic;
    bad.decay = f32::NAN;
    assert_eq!(bad.validate(), Err(PlateError::InvalidDecay));

    bad = classic;
    bad.input_diffusion_1 = 0.99;
    assert_eq!(bad.validate(), Err(PlateError::InvalidInputDiffusion));

    bad = classic;
    bad.decay_diffusion_2 = -0.1;
    assert_eq!(bad.validate(), Err(PlateError::InvalidDecayDiffusion));

    bad = classic;
    bad.mod_rate_hz = 12.0;
    assert_eq!(bad.validate(), Err(PlateError::InvalidModRateHz));

    bad = classic;
    bad.mod_depth_samples = 32.0;
    assert_eq!(bad.validate(), Err(PlateError::InvalidModDepth));

    bad = classic;
    bad.mix = 1.2;
    assert_eq!(bad.validate(), Err(PlateError::InvalidMix));

    bad = classic;
    bad.output_gain = 10.0;
    assert_eq!(bad.validate(), Err(PlateError::InvalidOutputGain));

    bad = classic;
    bad.size_scale = 0.1;
    assert_eq!(bad.validate(), Err(PlateError::InvalidSizeScale));
}

#[test]
fn impulse_response_is_finite_decorrelated_and_decays() {
    let mut cfg = PlateConfig::dattorro_classic(48000.0);
    cfg.pre_delay_ms = 0.0;
    cfg.mix = 1.0;
    cfg.decay = 0.45;
    cfg.damping = 0.2;

    let reverb_res = DattorroPlateReverb::new(cfg);
    assert!(reverb_res.is_ok());
    let Ok(mut reverb) = reverb_res else {
        return;
    };

    let total = 24000usize;
    let mut left_out = vec![0.0_f32; total];
    let mut right_out = vec![0.0_f32; total];

    for i in 0..total {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (ol, or) = reverb.process_frame(inp, inp);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        left_out[i] = ol;
        right_out[i] = or;
    }

    let early_e = energy_of(&left_out[0..8000]);
    let late_e = energy_of(&left_out[16000..24000]);
    assert!(early_e > 1.0e-4);
    assert!(late_e < early_e);

    let mut diff_sum = 0.0_f32;
    for i in 0..8000 {
        diff_sum += (left_out[i] - right_out[i]).abs();
    }
    assert!(diff_sum > 1.0e-2);
}

#[test]
fn bypass_and_mix_endpoints_match_expected() {
    let mut cfg = PlateConfig::dattorro_classic(48000.0);
    cfg.bypass = true;
    let Ok(mut reverb) = DattorroPlateReverb::new(cfg) else {
        assert!(false);
        return;
    };

    let (ol, or) = reverb.process_frame(0.42, -0.37);
    assert!((ol - 0.42).abs() < 1.0e-6);
    assert!((or + 0.37).abs() < 1.0e-6);

    cfg.bypass = false;
    cfg.mix = 0.0;
    cfg.output_gain = 1.0;
    assert!(reverb.reconfigure(cfg).is_ok());
    reverb.reset();

    let (dry_l, dry_r) = reverb.process_frame(0.25, -0.5);
    assert!((dry_l - 0.25).abs() < 1.0e-6);
    assert!((dry_r + 0.5).abs() < 1.0e-6);
}

#[test]
fn freeze_mode_sustains_tank_energy() {
    let mut cfg = PlateConfig::dattorro_classic(48000.0);
    cfg.pre_delay_ms = 0.0;
    cfg.mix = 1.0;
    cfg.decay = 0.7;
    cfg.damping = 0.0;

    let Ok(mut reverb) = DattorroPlateReverb::new(cfg) else {
        assert!(false);
        return;
    };

    for i in 0..4096 {
        let s = if i < 64 { 0.3 } else { 0.0 };
        let _ = reverb.process_frame(s, s);
    }

    cfg.freeze = true;
    assert!(reverb.reconfigure(cfg).is_ok());
    let e_before = reverb.tank_energy();
    assert!(e_before > 1.0e-4);

    for _ in 0..16000 {
        let (ol, or) = reverb.process_frame(0.0, 0.0);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }
    let e_after = reverb.tank_energy();
    assert!(e_after > e_before * 0.5);
}

#[test]
fn damping_reduces_tail_energy_relative_to_undamped() {
    let mut cfg = PlateConfig::dattorro_classic(48000.0);
    cfg.pre_delay_ms = 0.0;
    cfg.mix = 1.0;
    cfg.decay = 0.65;
    cfg.damping = 0.0;

    let Ok(mut reverb) = DattorroPlateReverb::new(cfg) else {
        assert!(false);
        return;
    };

    let mut eb = 0.0_f32;
    for i in 0..16000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (bl, br) = reverb.process_frame(x, x);
        if i >= 4000 {
            eb += bl * bl + br * br;
        }
    }

    cfg.damping = 0.75;
    assert!(reverb.reconfigure(cfg).is_ok());
    reverb.reset();

    let mut ed = 0.0_f32;
    for i in 0..16000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (dl, dr) = reverb.process_frame(x, x);
        if i >= 4000 {
            ed += dl * dl + dr * dr;
        }
    }
    assert!(ed < eb);
}

#[test]
fn block_interleaved_and_f64_processing_and_errors() {
    let cfg = PlateConfig::dattorro_classic(48000.0);
    let Ok(mut reverb) = DattorroPlateReverb::new(cfg) else {
        assert!(false);
        return;
    };

    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        reverb.process_block_in_place(&mut empty_l, &mut empty_r),
        Err(PlateError::EmptyBlock)
    );

    let mut m_l = [0.1_f32; 4];
    let mut m_r = [0.1_f32; 3];
    assert_eq!(
        reverb.process_block_in_place(&mut m_l, &mut m_r),
        Err(PlateError::BufferLengthMismatch)
    );

    let mut nan_l = [0.1_f32, f32::NAN];
    let mut nan_r = [0.1_f32, 0.2_f32];
    assert_eq!(
        reverb.process_block_checked(&mut nan_l, &mut nan_r),
        Err(PlateError::NonFiniteInput)
    );

    let mut odd_interleaved = [0.1_f32; 3];
    assert_eq!(
        reverb.process_stereo_interleaved(&mut odd_interleaved),
        Err(PlateError::BufferLengthMismatch)
    );

    let src_l = [0.5_f32, -0.25, 0.125, 0.0, 0.0, 0.0, 0.0, 0.0];
    let src_r = [-0.25_f32, 0.5, 0.0, 0.125, 0.0, 0.0, 0.0, 0.0];

    let mut ref_l = [0.0_f32; 8];
    let mut ref_r = [0.0_f32; 8];
    for i in 0..8 {
        let (fl, fr) = reverb.process_frame(src_l[i], src_r[i]);
        ref_l[i] = fl;
        ref_r[i] = fr;
    }

    reverb.reset();
    let mut l_blk = src_l;
    let mut r_blk = src_r;
    assert!(
        reverb
            .process_block_in_place(&mut l_blk, &mut r_blk)
            .is_ok()
    );

    reverb.reset();
    let mut inter = [0.0_f32; 16];
    for i in 0..8 {
        inter[i * 2] = src_l[i];
        inter[i * 2 + 1] = src_r[i];
    }
    assert!(reverb.process_stereo_interleaved(&mut inter).is_ok());

    reverb.reset();
    for i in 0..8 {
        let (dl, dr) = reverb.process_frame_f64(src_l[i] as f64, src_r[i] as f64);
        assert!((ref_l[i] - l_blk[i]).abs() < 1.0e-6);
        assert!((ref_r[i] - r_blk[i]).abs() < 1.0e-6);
        assert!((ref_l[i] - inter[i * 2]).abs() < 1.0e-6);
        assert!((ref_r[i] - inter[i * 2 + 1]).abs() < 1.0e-6);
        assert!((ref_l[i] - dl as f32).abs() < 1.0e-6);
        assert!((ref_r[i] - dr as f32).abs() < 1.0e-6);
    }

    reverb.reset();
    assert!(reverb.is_quiescent(0.0));
}

#[test]
fn rt60_estimate_scales_with_decay_and_freeze() {
    let mut cfg = PlateConfig::dattorro_classic(48000.0);
    cfg.decay = 0.2;
    let Ok(mut reverb) = DattorroPlateReverb::new(cfg) else {
        assert!(false);
        return;
    };
    let rt_short = reverb.estimate_rt60_ms();

    cfg.decay = 0.8;
    assert!(reverb.reconfigure(cfg).is_ok());
    let rt_long = reverb.estimate_rt60_ms();
    assert!(rt_long > rt_short);

    cfg.freeze = true;
    assert!(reverb.reconfigure(cfg).is_ok());
    assert!(reverb.estimate_rt60_ms().is_infinite());
}
