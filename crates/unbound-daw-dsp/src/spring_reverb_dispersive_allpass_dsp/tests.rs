use super::{
    SpringDispersiveConfig, SpringDispersiveError, SpringReverbDispersiveDsp, SpringTankPreset,
};

#[test]
fn config_validation_rejects_invalid_params_with_zh_messages() {
    let mut cfg = SpringDispersiveConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 100.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(SpringDispersiveError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    cfg = SpringDispersiveConfig::default();
    cfg.stage_count = 1;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidStageCount)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.allpass_coeff = 0.995;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidAllpassCoefficient)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.dispersion_spread = 1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidDispersionSpread)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.spring_delay_ms = 0.2;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidDelayMs)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.decay_feedback = 0.99;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidDecayFeedback)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.damping_hz = 30_000.0;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidDampingHz)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.highpass_hz = 5.0;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidHighpassHz)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.drive_db = 40.0;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidDriveDb)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.cross_coupling = 0.95;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidCrossCoupling)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.mod_rate_hz = 20.0;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidModRateHz)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.mod_depth_ms = 10.0;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidModDepthMs)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.pre_delay_ms = 120.0;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidPreDelayMs)
    );

    cfg = SpringDispersiveConfig::default();
    cfg.mix = -0.1;
    assert_eq!(
        cfg.validate().err(),
        Some(SpringDispersiveError::InvalidMix)
    );
}

#[test]
fn presets_validate_and_produce_distinct_responses() {
    let presets = [
        SpringTankPreset::ShortVintage,
        SpringTankPreset::ClassicMedium,
        SpringTankPreset::LongSurf,
        SpringTankPreset::DarkPlateHybrid,
    ];
    let mut energies = [0.0f32; 4];
    for (p_idx, preset) in presets.iter().enumerate() {
        let mut cfg = SpringDispersiveConfig::with_preset(*preset, 48_000.0);
        cfg.mix = 1.0;
        assert!(cfg.validate().is_ok());
        let dsp_res = SpringReverbDispersiveDsp::new(cfg);
        assert!(dsp_res.is_ok());
        if let Ok(mut dsp) = dsp_res {
            let mut sum_sq = 0.0f32;
            let mut n = 0usize;
            while n < 4_000 {
                let imp = if n == 0 { 0.8f32 } else { 0.0f32 };
                let (l, r) = dsp.process_frame(imp, imp);
                assert!(l.is_finite());
                assert!(r.is_finite());
                sum_sq += l * l + r * r;
                n += 1;
            }
            energies[p_idx] = sum_sq;
            assert!(sum_sq > 0.0);
        }
    }
    assert!(energies[2] > energies[0]);
}

#[test]
fn dispersive_impulse_tail_decays_and_stays_bounded() {
    let mut cfg = SpringDispersiveConfig::with_preset(SpringTankPreset::ClassicMedium, 48_000.0);
    cfg.mix = 1.0;
    cfg.pre_delay_ms = 0.0;
    let dsp_res = SpringReverbDispersiveDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut early_energy = 0.0f64;
        let mut late_energy = 0.0f64;
        let mut idx = 0usize;
        while idx < 24_000 {
            let x = if idx == 0 { 1.0f32 } else { 0.0f32 };
            let (l, r) = dsp.process_frame(x, -x * 0.5);
            assert!(l.is_finite());
            assert!(r.is_finite());
            assert!(l.abs() <= 1.0);
            assert!(r.abs() <= 1.0);
            let e = (l as f64) * (l as f64) + (r as f64) * (r as f64);
            if idx >= 1_000 && idx < 6_000 {
                early_energy += e;
            } else if idx >= 18_000 {
                late_energy += e;
            }
            idx += 1;
        }
        assert!(early_energy > 0.0);
        assert!(late_energy < early_energy);
        assert!(dsp.telemetry().processed_frames == 24_000);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let cfg = SpringDispersiveConfig::default();
    let dsp_res = SpringReverbDispersiveDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let (l0, r0) = dsp.process_frame(f32::NAN, f32::INFINITY);
        assert!(l0.is_finite());
        assert!(r0.is_finite());
        let (l1, r1) = dsp.process_frame(f32::NEG_INFINITY, 0.25);
        assert!(l1.is_finite());
        assert!(r1.is_finite());
        let mut n = 0usize;
        while n < 512 {
            let (l, r) = dsp.process_frame(0.0, 0.0);
            assert!(l.is_finite());
            assert!(r.is_finite());
            n += 1;
        }
    }
}

#[test]
fn bypass_and_reset_are_bit_exact() {
    let mut cfg = SpringDispersiveConfig::default();
    cfg.bypassed = true;
    let dsp_res = SpringReverbDispersiveDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let (l, r) = dsp.process_frame(0.37, -0.61);
        assert_eq!(l.to_bits(), 0.37f32.to_bits());
        assert_eq!(r.to_bits(), (-0.61f32).to_bits());

        dsp.set_bypassed(false);
        let mut run1 = [(0.0f32, 0.0f32); 64];
        let mut i = 0usize;
        while i < 64 {
            let sig = if i == 0 { 0.5 } else { 0.0 };
            run1[i] = dsp.process_frame(sig, sig);
            i += 1;
        }

        dsp.reset();
        assert_eq!(dsp.telemetry().processed_frames, 0);
        assert_eq!(dsp.telemetry().wet_peak_l, 0.0);

        let mut j = 0usize;
        while j < 64 {
            let sig = if j == 0 { 0.5 } else { 0.0 };
            let pair = dsp.process_frame(sig, sig);
            assert_eq!(pair.0.to_bits(), run1[j].0.to_bits());
            assert_eq!(pair.1.to_bits(), run1[j].1.to_bits());
            j += 1;
        }
    }
}

#[test]
fn stereo_buffer_apis_and_length_mismatch_error() {
    let cfg = SpringDispersiveConfig::default();
    let dsp_res = SpringReverbDispersiveDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let in_l = [0.5f32, 0.0, -0.25, 0.1];
        let in_r = [0.25f32, 0.1, 0.0, -0.1];
        let mut out_l = [0.0f32; 4];
        let mut out_r = [0.0f32; 4];
        assert!(
            dsp.process_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
                .is_ok()
        );

        let mut short_out = [0.0f32; 2];
        assert_eq!(
            dsp.process_stereo(&in_l, &in_r, &mut short_out, &mut out_r)
                .err(),
            Some(SpringDispersiveError::InvalidBufferLength)
        );

        let mut buf_l = in_l;
        let mut buf_r = in_r;
        assert!(dsp.process_stereo_in_place(&mut buf_l, &mut buf_r).is_ok());
        assert_eq!(
            dsp.process_stereo_in_place(&mut buf_l, &mut short_out)
                .err(),
            Some(SpringDispersiveError::InvalidBufferLength)
        );

        let mono_out = dsp.process_mono(0.25);
        assert!(mono_out.is_finite());
    }
}

#[test]
fn damping_and_mix_setters_validate_and_update() {
    let cfg = SpringDispersiveConfig::default();
    let dsp_res = SpringReverbDispersiveDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        assert_eq!(
            dsp.set_mix(1.2).err(),
            Some(SpringDispersiveError::InvalidMix)
        );
        assert!(dsp.set_mix(0.6).is_ok());
        assert_eq!(dsp.config().mix, 0.6);

        assert_eq!(
            dsp.set_decay_feedback(0.999).err(),
            Some(SpringDispersiveError::InvalidDecayFeedback)
        );
        assert!(dsp.set_decay_feedback(0.55).is_ok());
        assert_eq!(dsp.config().decay_feedback, 0.55);

        assert_eq!(
            dsp.set_damping_hz(50.0).err(),
            Some(SpringDispersiveError::InvalidDampingHz)
        );
        assert!(dsp.set_damping_hz(3_200.0).is_ok());
        assert_eq!(dsp.config().damping_hz, 3_200.0);
    }
}
