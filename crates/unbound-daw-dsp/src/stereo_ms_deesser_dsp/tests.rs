use super::*;

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &s in samples {
        let v = s as f64;
        sum += v * v;
    }
    sqrt_f64(sum / (samples.len() as f64))
}

fn fill_sine(buf: &mut [f32], sample_rate_hz: f64, freq_hz: f64, amp: f64) {
    for (i, sample) in buf.iter_mut().enumerate() {
        let phase = TAU * freq_hz * (i as f64) / sample_rate_hz;
        *sample = (amp * sin_f64(phase)) as f32;
    }
}

#[test]
fn core_math_helpers_are_accurate() {
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-9);
    assert!((sin_f64(PI * 0.5) - 1.0).abs() < 1.0e-7);
    assert!(cos_f64(PI * 0.5).abs() < 1.0e-7);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-8);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-8);
    assert!((db_to_linear(-6.0) - 0.501_187).abs() < 1.0e-4);
    assert!((linear_to_db(0.5) + 6.020_6).abs() < 1.0e-3);
}

#[test]
fn ms_encode_decode_round_trip() {
    let cases = [
        (0.8, -0.3),
        (0.0, 0.0),
        (-0.75, 0.5),
        (0.9, 0.9),
        (-0.4, -0.4),
    ];
    for (l, r) in cases {
        let (m, s) = encode_ms(l, r);
        let (rl, rr) = decode_ms(m, s);
        assert!((rl - l).abs() < 1.0e-12);
        assert!((rr - r).abs() < 1.0e-12);
    }
}

#[test]
fn validation_rejects_bad_params_with_chinese_messages() {
    let mut p = MsDeesserParams::default();
    p.sample_rate_hz = 100.0;
    let err = StereoMsDeesser::new(p).err();
    assert_eq!(err, Some(MsDeesserError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率"));
    }

    let mut p2 = MsDeesserParams::default();
    p2.mid_band.center_hz = 25_000.0;
    let err2 = StereoMsDeesser::new(p2).err();
    assert_eq!(err2, Some(MsDeesserError::InvalidCenterFrequency));
    if let Some(e) = err2 {
        assert!(e.message().contains("中心检测频率"));
    }

    let mut p3 = MsDeesserParams::default();
    p3.mix = 1.5;
    let err3 = StereoMsDeesser::new(p3).err();
    assert_eq!(err3, Some(MsDeesserError::InvalidMix));
    if let Some(e) = err3 {
        assert!(e.message().contains("干湿混合"));
    }
}

#[test]
fn bypass_is_transparent_after_settling() {
    let mut params = MsDeesserParams::default();
    params.bypass = true;
    let mut proc = match StereoMsDeesser::new(params) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    fill_sine(&mut left, 48_000.0, 6_500.0, 0.7);
    fill_sine(&mut right, 48_000.0, 6_500.0, 0.7);
    let orig_l = left;
    let orig_r = right;
    let res = proc.process_buffer(&mut left, &mut right);
    assert!(res.is_ok());
    for i in 0..left.len() {
        assert!((left[i] - orig_l[i]).abs() < 1.0e-6);
        assert!((right[i] - orig_r[i]).abs() < 1.0e-6);
    }
}

#[test]
fn mid_only_deesses_mid_and_preserves_side() {
    let sr = 48_000.0;
    let mut params = MsDeesserParams::default();
    params.target = DetectionTarget::MidOnly;
    params.mode = MsDeesserMode::Wideband;
    params.mid_band.center_hz = 6_500.0;
    params.mid_band.threshold_db = -26.0;
    params.mid_band.ratio = 8.0;
    params.mid_band.max_reduction_db = 12.0;
    params.mid_band.shelf_damping_slope = 0.0;

    let mut proc = match StereoMsDeesser::new(params) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };

    let mut mid_in = [0.0_f32; 2_048];
    let mut side_in = [0.0_f32; 2_048];
    fill_sine(&mut mid_in, sr, 6_500.0, 0.8);
    fill_sine(&mut side_in, sr, 1_000.0, 0.4);

    let mut left = [0.0_f32; 2_048];
    let mut right = [0.0_f32; 2_048];
    for i in 0..2_048 {
        let (l, r) = decode_ms(mid_in[i] as f64, side_in[i] as f64);
        left[i] = l as f32;
        right[i] = r as f32;
    }

    assert!(proc.process_buffer(&mut left, &mut right).is_ok());

    let mut mid_out = [0.0_f32; 512];
    let mut side_out = [0.0_f32; 512];
    for i in 0..512 {
        let idx = i + 1_536;
        let (m, s) = encode_ms(left[idx] as f64, right[idx] as f64);
        mid_out[i] = m as f32;
        side_out[i] = s as f32;
    }

    let in_mid_rms = rms(&mid_in[1_536..]);
    let out_mid_rms = rms(&mid_out);
    let in_side_rms = rms(&side_in[1_536..]);
    let out_side_rms = rms(&side_out);

    assert!(out_mid_rms < in_mid_rms * 0.6);
    assert!((out_side_rms - in_side_rms).abs() < 0.01);
    assert!(proc.telemetry().mid_gr_db < -3.0);
    assert!(proc.telemetry().side_gr_db.abs() < 1.0e-5);
}

#[test]
fn side_only_deesses_side_and_preserves_mid() {
    let sr = 48_000.0;
    let mut params = MsDeesserParams::default();
    params.target = DetectionTarget::SideOnly;
    params.mode = MsDeesserMode::Wideband;
    params.side_band.center_hz = 7_500.0;
    params.side_band.threshold_db = -28.0;
    params.side_band.ratio = 8.0;
    params.side_band.max_reduction_db = 12.0;
    params.side_band.shelf_damping_slope = 0.0;

    let mut proc = match StereoMsDeesser::new(params) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };

    let mut mid_in = [0.0_f32; 2_048];
    let mut side_in = [0.0_f32; 2_048];
    fill_sine(&mut mid_in, sr, 440.0, 0.45);
    fill_sine(&mut side_in, sr, 7_500.0, 0.75);

    let mut left = [0.0_f32; 2_048];
    let mut right = [0.0_f32; 2_048];
    for i in 0..2_048 {
        let (l, r) = decode_ms(mid_in[i] as f64, side_in[i] as f64);
        left[i] = l as f32;
        right[i] = r as f32;
    }

    assert!(proc.process_buffer(&mut left, &mut right).is_ok());

    let mut mid_out = [0.0_f32; 512];
    let mut side_out = [0.0_f32; 512];
    for i in 0..512 {
        let idx = i + 1_536;
        let (m, s) = encode_ms(left[idx] as f64, right[idx] as f64);
        mid_out[i] = m as f32;
        side_out[i] = s as f32;
    }

    assert!(rms(&side_out) < rms(&side_in[1_536..]) * 0.6);
    assert!((rms(&mid_out) - rms(&mid_in[1_536..])).abs() < 0.01);
    assert!(proc.telemetry().side_gr_db < -3.0);
    assert!(proc.telemetry().mid_gr_db.abs() < 1.0e-5);
}

#[test]
fn dynamic_shelf_and_split_band_attenuate_sibilance_more_than_low_tone() {
    let sr = 48_000.0;
    for mode in [MsDeesserMode::SplitBand, MsDeesserMode::DynamicShelf] {
        let mut params = MsDeesserParams::default();
        params.mode = mode;
        params.target = DetectionTarget::LinkedMs;
        params.mid_band.threshold_db = -28.0;
        params.mid_band.max_reduction_db = 14.0;
        params.mid_band.ratio = 10.0;
        params.damping_crossover_hz = 4_000.0;

        let mut proc = match StereoMsDeesser::new(params) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };

        let mut low_l = [0.0_f32; 2_048];
        let mut low_r = [0.0_f32; 2_048];
        fill_sine(&mut low_l, sr, 250.0, 0.5);
        fill_sine(&mut low_r, sr, 250.0, 0.5);
        let low_in_rms = rms(&low_l[1_536..]);
        assert!(proc.process_buffer(&mut low_l, &mut low_r).is_ok());
        let low_ratio = rms(&low_l[1_536..]) / low_in_rms;

        proc.reset();

        let mut hi_l = [0.0_f32; 2_048];
        let mut hi_r = [0.0_f32; 2_048];
        fill_sine(&mut hi_l, sr, 6_500.0, 0.7);
        fill_sine(&mut hi_r, sr, 6_500.0, 0.7);
        let hi_in_rms = rms(&hi_l[1_536..]);
        assert!(proc.process_buffer(&mut hi_l, &mut hi_r).is_ok());
        let hi_ratio = rms(&hi_l[1_536..]) / hi_in_rms;

        assert!(low_ratio > 0.85);
        assert!(hi_ratio < 0.65);
        assert!(hi_ratio < low_ratio * 0.75);
    }
}

#[test]
fn audition_modes_and_mismatch_error_work() {
    let mut params = MsDeesserParams::default();
    params.audition = AuditionMode::MidDelta;
    params.mid_band.threshold_db = -30.0;
    params.mid_band.max_reduction_db = 12.0;
    let mut proc = match StereoMsDeesser::new(params) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };

    let mut l = [0.0_f32; 1_024];
    let mut r = [0.0_f32; 1_024];
    fill_sine(&mut l, 48_000.0, 6_500.0, 0.8);
    fill_sine(&mut r, 48_000.0, 6_500.0, 0.8);
    assert!(proc.process_buffer(&mut l, &mut r).is_ok());
    assert!(rms(&l[512..]) > 0.05);

    let mut short = [0.0_f32; 10];
    let err = proc.process_buffer(&mut l, &mut short).err();
    assert_eq!(err, Some(MsDeesserError::MismatchedBufferLengths));
}

#[test]
fn handles_non_finite_samples_and_reset() {
    let mut proc = match StereoMsDeesser::new(MsDeesserParams::default()) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let (ol, or) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(proc.telemetry().processed_frames, 1);

    proc.reset();
    assert_eq!(proc.telemetry().processed_frames, 0);
    assert_eq!(proc.telemetry().mid_peak_gr_db, 0.0);
    assert_eq!(proc.telemetry().side_peak_gr_db, 0.0);
}
