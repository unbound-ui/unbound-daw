use super::*;

#[test]
fn fwht_8_conserves_energy_and_is_involution() {
    let input = [1.0f64, -2.5, 0.75, 3.2, -0.4, 1.8, -1.1, 0.6];
    let energy_in: f64 = input.iter().map(|x| x * x).sum();

    let mut out = input;
    fwht_8_normalized_f64(&mut out);
    let energy_out: f64 = out.iter().map(|x| x * x).sum();
    assert!((energy_in - energy_out).abs() < 1.0e-11);

    let mut back = out;
    fwht_8_normalized_f64(&mut back);
    for i in 0..8 {
        assert!((back[i] - input[i]).abs() < 1.0e-11);
    }
}

#[test]
fn fwht_8_matches_explicit_hadamard_matrix() {
    let input = [0.5f64, -1.0, 2.0, 0.25, -0.75, 1.5, -2.25, 0.1];
    let mut fast = input;
    fwht_8_normalized_f64(&mut fast);

    for r in 0..8 {
        let mut expected = 0.0;
        for c in 0..8 {
            expected += hadamard_8_entry(r, c) * input[c];
        }
        assert!((fast[r] - expected).abs() < 1.0e-12);
    }

    for r in 0..8 {
        for c in 0..8 {
            let mut dot = 0.0;
            for k in 0..8 {
                dot += hadamard_8_entry(r, k) * hadamard_8_entry(c, k);
            }
            let target = if r == c { 1.0 } else { 0.0 };
            assert!((dot - target).abs() < 1.0e-12);
        }
    }
}

#[test]
fn fwht_8_f32_energy_conservation() {
    let input = [0.2f32, -0.9, 0.4, 0.7, -0.3, 0.5, -0.6, 0.8];
    let energy_in: f32 = input.iter().map(|x| x * x).sum();
    let mut out = input;
    fwht_8_normalized_f32(&mut out);
    let energy_out: f32 = out.iter().map(|x| x * x).sum();
    assert!((energy_in - energy_out).abs() < 1.0e-5);
}

#[test]
fn coprime_delay_lines_across_sample_rates_and_room_sizes() {
    let rates = [16000.0, 44100.0, 48000.0, 96000.0];
    let rooms = [0.25, 0.65, 1.0, 1.35];
    for &sr in &rates {
        for &room in &rooms {
            let delays = compute_coprime_delays(sr, room);
            assert!(verify_delay_lines_coprime(&delays));
            for &d in &delays {
                assert!(d >= 64 && d < 4096);
            }
        }
    }
}

#[test]
fn rt60_channel_coefficients_behave_monotonically() {
    let short = compute_rt60_channel_coeffs(1511, 48000.0, 0.4, 0.5).ok();
    let long = compute_rt60_channel_coeffs(1511, 48000.0, 4.0, 0.5).ok();
    assert!(short.is_some() && long.is_some());
    if let (Some(s), Some(l)) = (short, long) {
        assert!(l.dc_gain > s.dc_gain);
        assert!(s.dc_gain > 0.0 && l.dc_gain < 1.0);
        assert!(s.nyquist_gain <= s.dc_gain);
        assert!(l.nyquist_gain <= l.dc_gain);
        assert!(s.damping_pole > 0.0 && s.damping_pole < 1.0);
    }

    let flat = compute_rt60_channel_coeffs(1511, 48000.0, 2.0, 1.0).ok();
    assert!(flat.is_some());
    if let Some(f) = flat {
        assert!((f.dc_gain - f.nyquist_gain).abs() < 1.0e-5);
        assert!(f.damping_pole.abs() < 1.0e-5);
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = FdnConfig::default_studio();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidSampleRate)
    );

    cfg = FdnConfig::default_studio();
    cfg.rt60_seconds = 0.01;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidRt60)
    );

    cfg = FdnConfig::default_studio();
    cfg.hf_damping_ratio = 1.5;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidHfDampingRatio)
    );

    cfg = FdnConfig::default_studio();
    cfg.room_size = 2.0;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidRoomSize)
    );

    cfg = FdnConfig::default_studio();
    cfg.pre_delay_ms = 500.0;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidPreDelayMs)
    );

    cfg = FdnConfig::default_studio();
    cfg.mix = -0.1;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidMix)
    );

    cfg = FdnConfig::default_studio();
    cfg.stereo_width = 3.0;
    assert_eq!(
        FdnHadamardReverb::new(cfg).err(),
        Some(FdnError::InvalidStereoWidth)
    );

    let msg = format!("{}", FdnError::InvalidRt60);
    assert!(msg.contains("RT60"));
    assert!(msg.contains("秒"));
    assert!(msg.contains("无效"));
}

#[test]
fn impulse_response_decays_and_stays_bounded() {
    let mut cfg = FdnConfig::default_studio();
    cfg.rt60_seconds = 0.5;
    cfg.mix = 1.0;
    cfg.pre_delay_ms = 0.0;
    cfg.hf_damping_ratio = 0.5;

    let reverb_res = FdnHadamardReverb::new(cfg);
    assert!(reverb_res.is_ok());
    if let Ok(mut reverb) = reverb_res {
        let mut early_energy = 0.0f64;
        let mut late_energy = 0.0f64;
        let mut max_abs = 0.0f32;
        for i in 0..32000 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let res = reverb.process_frame(x, x);
            assert!(res.is_ok());
            if let Ok((l, r)) = res {
                assert!(l.is_finite() && r.is_finite());
                let m = l.abs().max(r.abs());
                if m > max_abs {
                    max_abs = m;
                }
                let e = (l as f64) * (l as f64) + (r as f64) * (r as f64);
                if (1000..8000).contains(&i) {
                    early_energy += e;
                } else if i >= 24000 {
                    late_energy += e;
                }
            }
        }
        assert!(early_energy > 1.0e-5);
        assert!(late_energy < early_energy * 0.15);
        assert!(max_abs < 2.0);
        assert_eq!(reverb.telemetry().frames_processed, 32000);
    }
}

#[test]
fn stereo_spread_and_non_finite_handling() {
    let mut cfg = FdnConfig::default_studio();
    cfg.strict_finite_input = false;
    cfg.mix = 1.0;
    cfg.stereo_width = 1.5;

    if let Ok(mut reverb) = FdnHadamardReverb::new(cfg) {
        let res = reverb.process_frame(f32::NAN, f32::INFINITY);
        assert!(res.is_ok());
        assert_eq!(reverb.telemetry().sanitized_samples, 2);

        let mut left = [1.0f32, 0.0, -0.5, 0.25];
        let mut right = [0.0f32, 1.0, 0.5, -0.25];
        assert!(reverb.process_stereo_buffer(&mut left, &mut right).is_ok());

        let mut bad_right = [0.0f32; 3];
        assert_eq!(
            reverb.process_stereo_buffer(&mut left, &mut bad_right),
            Err(FdnError::MismatchedBufferLength)
        );

        let mono = [0.5f32, -0.25, 0.1, 0.0];
        let mut out_l = [0.0f32; 4];
        let mut out_r = [0.0f32; 4];
        assert!(
            reverb
                .process_mono_to_stereo(&mono, &mut out_l, &mut out_r)
                .is_ok()
        );
    }

    cfg.strict_finite_input = true;
    if let Ok(mut strict_reverb) = FdnHadamardReverb::new(cfg) {
        assert_eq!(
            strict_reverb.process_frame(f32::NAN, 0.0),
            Err(FdnError::NonFiniteInput)
        );
    }
}

#[test]
fn all_presets_initialize_and_reset_cleanly() {
    let presets = [
        FdnPreset::TightRoom,
        FdnPreset::WarmStudio,
        FdnPreset::ConcertHall,
        FdnPreset::Cathedral,
        FdnPreset::BrightPlate,
        FdnPreset::DarkChamber,
    ];
    for &preset in &presets {
        let res = FdnHadamardReverb::from_preset(preset, 48000.0);
        assert!(res.is_ok());
        if let Ok(mut rev) = res {
            assert!(verify_delay_lines_coprime(&rev.delay_lengths()));
            assert!(rev.process_frame(0.5, -0.5).is_ok());
            rev.reset();
            assert_eq!(rev.telemetry().frames_processed, 0);
            let out = rev.process_frame(0.0, 0.0);
            assert_eq!(out, Ok((0.0, 0.0)));
        }
    }
}
