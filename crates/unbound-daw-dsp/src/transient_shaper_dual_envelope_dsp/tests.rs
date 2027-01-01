use super::{
    DualEnvelopeTransientShaper, TransientShaperConfig, TransientShaperError, db_to_linear,
    exp_f64, linear_to_dbfs, ln_f64, tanh_f32,
};

fn build_shaper(config: TransientShaperConfig) -> DualEnvelopeTransientShaper {
    match DualEnvelopeTransientShaper::new(config) {
        Ok(shaper) => shaper,
        Err(_) => {
            assert!(false);
            loop {}
        }
    }
}

#[test]
fn silence_steady_state_is_zero_and_neutral_gain() {
    let mut config = TransientShaperConfig::default();
    config.attack_gain_db = 12.0;
    config.sustain_gain_db = -12.0;
    let mut shaper = build_shaper(config);

    let mut buf = [0.0_f32; 512];
    shaper.process_mono_block(&mut buf);

    for sample in buf {
        assert_eq!(sample, 0.0);
    }
    let tel = shaper.telemetry();
    assert_eq!(tel.processed_frames, 512);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert!(tel.attack_gain_db.abs() < 1.0e-5);
    assert!(tel.sustain_gain_db.abs() < 1.0e-5);
    assert!(tel.total_gain_db.abs() < 1.0e-5);
    assert!(!tel.soft_clip_active);
}

#[test]
fn impulse_transient_boost_and_cut_behave_as_expected() {
    let mut base_cfg = TransientShaperConfig::default();
    base_cfg.sidechain_hpf_hz = 0.0;
    base_cfg.soft_clip_enabled = false;
    base_cfg.gain_smoothing_ms = 0.3;
    base_cfg.fast_attack_ms = 0.2;
    base_cfg.slow_attack_ms = 30.0;

    let mut boost_cfg = base_cfg;
    boost_cfg.attack_gain_db = 12.0;

    let mut cut_cfg = base_cfg;
    cut_cfg.attack_gain_db = -12.0;

    let mut neutral = build_shaper(base_cfg);
    let mut boosted = build_shaper(boost_cfg);
    let mut cut = build_shaper(cut_cfg);

    let mut peak_neutral = 0.0_f32;
    let mut peak_boosted = 0.0_f32;
    let mut energy_neutral = 0.0_f64;
    let mut energy_boosted = 0.0_f64;
    let mut energy_cut = 0.0_f64;

    for i in 0..320 {
        let x = if (16..160).contains(&i) {
            0.4_f32
        } else {
            0.0_f32
        };
        let yn = neutral.process_mono_sample(x);
        let yb = boosted.process_mono_sample(x);
        let yc = cut.process_mono_sample(x);
        if yn.abs() > peak_neutral {
            peak_neutral = yn.abs();
        }
        if yb.abs() > peak_boosted {
            peak_boosted = yb.abs();
        }
        if (16..160).contains(&i) {
            energy_neutral += (yn as f64) * (yn as f64);
            energy_boosted += (yb as f64) * (yb as f64);
            energy_cut += (yc as f64) * (yc as f64);
        }
    }

    assert!(peak_boosted > peak_neutral * 1.4);
    assert!(energy_boosted > energy_neutral * 1.8);
    assert!(energy_cut < energy_neutral * 0.5);
}

#[test]
fn sustain_boost_and_cut_shape_decay_tail() {
    let mut base_cfg = TransientShaperConfig::default();
    base_cfg.sidechain_hpf_hz = 0.0;
    base_cfg.soft_clip_enabled = false;
    base_cfg.fast_attack_ms = 0.5;
    base_cfg.fast_release_ms = 10.0;
    base_cfg.slow_attack_ms = 15.0;
    base_cfg.slow_release_ms = 300.0;
    base_cfg.gain_smoothing_ms = 2.0;

    let mut boost_cfg = base_cfg;
    boost_cfg.sustain_gain_db = 12.0;

    let mut cut_cfg = base_cfg;
    cut_cfg.sustain_gain_db = -12.0;

    let mut neutral = build_shaper(base_cfg);
    let mut boosted = build_shaper(boost_cfg);
    let mut cut = build_shaper(cut_cfg);

    let mut tail_energy_neutral = 0.0_f64;
    let mut tail_energy_boosted = 0.0_f64;
    let mut tail_energy_cut = 0.0_f64;

    for i in 0..4800 {
        let x = if i < 1200 {
            0.5_f32
        } else {
            let decay_step = (i - 1200) as f64;
            (0.5 * exp_f64(-decay_step / 900.0)) as f32
        };
        let yn = neutral.process_mono_sample(x) as f64;
        let yb = boosted.process_mono_sample(x) as f64;
        let yc = cut.process_mono_sample(x) as f64;
        if (1800..4200).contains(&i) {
            tail_energy_neutral += yn * yn;
            tail_energy_boosted += yb * yb;
            tail_energy_cut += yc * yc;
        }
    }

    assert!(tail_energy_boosted > tail_energy_neutral * 1.3);
    assert!(tail_energy_cut < tail_energy_neutral * 0.75);
}

#[test]
fn stereo_link_full_consistency_versus_dual_mono_independence() {
    let mut linked_cfg = TransientShaperConfig::default();
    linked_cfg.sidechain_hpf_hz = 0.0;
    linked_cfg.soft_clip_enabled = false;
    linked_cfg.attack_gain_db = 12.0;
    linked_cfg.gain_smoothing_ms = 0.5;
    linked_cfg.stereo_link = 1.0;

    let mut unlinked_cfg = linked_cfg;
    unlinked_cfg.stereo_link = 0.0;

    let mut linked = build_shaper(linked_cfg);
    let mut unlinked = build_shaper(unlinked_cfg);

    for _ in 0..2400 {
        let _ = linked.process_stereo_sample(0.05, 0.05);
        let _ = unlinked.process_stereo_sample(0.05, 0.05);
    }

    let mut linked_right_peak = 0.0_f32;
    let mut unlinked_right_peak = 0.0_f32;

    for i in 0..200 {
        let left_in = if (20..120).contains(&i) {
            0.7_f32
        } else {
            0.05_f32
        };
        let right_in = 0.05_f32;
        let (_, r_linked) = linked.process_stereo_sample(left_in, right_in);
        let (_, r_unlinked) = unlinked.process_stereo_sample(left_in, right_in);
        if r_linked.abs() > linked_right_peak {
            linked_right_peak = r_linked.abs();
        }
        if r_unlinked.abs() > unlinked_right_peak {
            unlinked_right_peak = r_unlinked.abs();
        }
    }

    assert!(linked_right_peak > unlinked_right_peak * 1.4);

    let mut sym_shaper = build_shaper(linked_cfg);
    for i in 0..128 {
        let v = if (10..30).contains(&i) {
            0.5_f32
        } else {
            0.1_f32
        };
        let (l_out, r_out) = sym_shaper.process_stereo_sample(v, v);
        assert!((l_out - r_out).abs() < 1.0e-6);
    }
}

#[test]
fn sidechain_hpf_attenuates_dc_offset_triggering() {
    let mut hpf_on_cfg = TransientShaperConfig::default();
    hpf_on_cfg.sidechain_hpf_hz = 200.0;
    hpf_on_cfg.attack_gain_db = 15.0;
    hpf_on_cfg.soft_clip_enabled = false;

    let mut hpf_off_cfg = hpf_on_cfg;
    hpf_off_cfg.sidechain_hpf_hz = 0.0;

    let mut with_hpf = build_shaper(hpf_on_cfg);
    let mut without_hpf = build_shaper(hpf_off_cfg);

    for _ in 0..2000 {
        let _ = with_hpf.process_mono_sample(0.4);
        let _ = without_hpf.process_mono_sample(0.4);
    }

    assert!(with_hpf.telemetry().fast_envelope < 0.05);
    assert!(without_hpf.telemetry().fast_envelope > 0.35);
}

#[test]
fn soft_clipper_bounds_high_peaks_smoothly() {
    let mut cfg = TransientShaperConfig::default();
    cfg.attack_gain_db = 24.0;
    cfg.sidechain_hpf_hz = 0.0;
    cfg.soft_clip_enabled = true;
    cfg.soft_clip_threshold = 0.8;
    cfg.gain_smoothing_ms = 0.2;

    let mut shaper = build_shaper(cfg);
    let mut saw_clip = false;
    for i in 0..256 {
        let x = if (8..64).contains(&i) {
            0.9_f32
        } else {
            0.0_f32
        };
        let y = shaper.process_mono_sample(x);
        assert!(y.is_finite());
        assert!(y.abs() <= cfg.soft_clip_threshold + 1.0e-5);
        if shaper.telemetry().soft_clip_active {
            saw_clip = true;
        }
    }
    assert!(saw_clip);
}

#[test]
fn nan_inf_and_subnormal_inputs_are_sanitized() {
    let mut shaper = build_shaper(TransientShaperConfig::default());
    let hazards = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-42_f32,
        -1.0e-42_f32,
        0.25_f32,
    ];
    for x in hazards {
        let y = shaper.process_mono_sample(x);
        assert!(y.is_finite());
    }
    let (l, r) = shaper.process_stereo_sample(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
}

#[test]
fn reset_produces_bit_exact_deterministic_replay() {
    let mut cfg = TransientShaperConfig::default();
    cfg.attack_gain_db = 9.0;
    cfg.sustain_gain_db = -6.0;
    cfg.stereo_link = 0.65;

    let mut shaper = build_shaper(cfg);
    let mut left_a = [0.0_f32; 128];
    let mut right_a = [0.0_f32; 128];
    for i in 0..128 {
        left_a[i] = if i % 32 < 6 { 0.6 } else { 0.1 };
        right_a[i] = if i % 24 < 4 { -0.5 } else { 0.05 };
    }
    let mut left_b = left_a;
    let mut right_b = right_a;

    assert!(
        shaper
            .process_stereo_block(&mut left_a, &mut right_a)
            .is_ok()
    );
    let tel_a = shaper.telemetry();

    shaper.reset();
    assert!(
        shaper
            .process_stereo_block(&mut left_b, &mut right_b)
            .is_ok()
    );
    let tel_b = shaper.telemetry();

    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);
    assert_eq!(tel_a, tel_b);
}

#[test]
fn invalid_parameters_return_simplified_chinese_errors() {
    let cases: [(&dyn Fn(&mut TransientShaperConfig), TransientShaperError); 15] = [
        (
            &|c| c.sample_rate_hz = 0.0,
            TransientShaperError::InvalidSampleRate,
        ),
        (
            &|c| c.fast_attack_ms = 0.0,
            TransientShaperError::InvalidFastAttackMs,
        ),
        (
            &|c| c.fast_release_ms = 0.1,
            TransientShaperError::InvalidFastReleaseMs,
        ),
        (
            &|c| c.slow_attack_ms = 0.5,
            TransientShaperError::InvalidSlowAttackMs,
        ),
        (
            &|c| c.slow_release_ms = 5.0,
            TransientShaperError::InvalidSlowReleaseMs,
        ),
        (
            &|c| {
                c.fast_attack_ms = 25.0;
                c.slow_attack_ms = 20.0;
            },
            TransientShaperError::InvalidEnvelopeTimeOrdering,
        ),
        (
            &|c| c.attack_gain_db = 30.0,
            TransientShaperError::InvalidAttackGainDb,
        ),
        (
            &|c| c.sustain_gain_db = -30.0,
            TransientShaperError::InvalidSustainGainDb,
        ),
        (
            &|c| c.gain_smoothing_ms = f32::NAN,
            TransientShaperError::InvalidGainSmoothingMs,
        ),
        (
            &|c| c.stereo_link = 1.5,
            TransientShaperError::InvalidStereoLink,
        ),
        (
            &|c| c.sidechain_hpf_hz = 5.0,
            TransientShaperError::InvalidSidechainHpfHz,
        ),
        (
            &|c| c.soft_clip_threshold = 0.01,
            TransientShaperError::InvalidSoftClipThreshold,
        ),
        (
            &|c| c.sensitivity = 10.0,
            TransientShaperError::InvalidSensitivity,
        ),
        (
            &|c| c.dry_wet_mix = -0.1,
            TransientShaperError::InvalidDryWetMix,
        ),
        (
            &|c| c.output_trim_db = 40.0,
            TransientShaperError::InvalidOutputTrimDb,
        ),
    ];

    for (mutate, expected) in cases {
        let mut cfg = TransientShaperConfig::default();
        mutate(&mut cfg);
        let result = DualEnvelopeTransientShaper::new(cfg);
        assert_eq!(result.err(), Some(expected));
        assert!(expected.message().contains("无效"));
    }

    let mut shaper = build_shaper(TransientShaperConfig::default());
    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 3];
    let mismatch = shaper.process_stereo_block(&mut left, &mut right);
    assert_eq!(mismatch, Err(TransientShaperError::BufferLengthMismatch));
    assert!(
        TransientShaperError::BufferLengthMismatch
            .message()
            .contains("不一致")
    );
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-10);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-10);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear(6.0206) - 2.0).abs() < 1.0e-3);
    assert!((linear_to_dbfs(1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_dbfs(0.5) - (-6.0206)).abs() < 1.0e-2);
    assert!((tanh_f32(0.0) - 0.0).abs() < 1.0e-6);
    assert!(tanh_f32(5.0) > 0.999);
    assert!(tanh_f32(-5.0) < -0.999);
}
