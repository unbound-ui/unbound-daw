use super::{ParallelNycConfig, ParallelNycError, ParallelNycSmashBusDsp, cos_f32, sin_f32};

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    let diff = if a > b { a - b } else { b - a };
    diff <= tol
}

fn abs_f32(v: f32) -> f32 {
    if v < 0.0_f32 { -v } else { v }
}

#[test]
fn default_config_is_valid_and_reports_chinese_errors() {
    let cfg = ParallelNycConfig::default();
    assert!(cfg.validate().is_ok());

    let mut bad = cfg;
    bad.sample_rate_hz = 1_000.0_f32;
    assert_eq!(bad.validate(), Err(ParallelNycError::InvalidSampleRate));
    assert!(
        ParallelNycError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_blend = cfg;
    bad_blend.blend = 1.5_f32;
    assert_eq!(bad_blend.validate(), Err(ParallelNycError::InvalidBlend));
    assert!(
        ParallelNycError::InvalidBlend
            .message_zh()
            .contains("并联混合")
    );

    let mut bad_nyquist = cfg;
    bad_nyquist.sample_rate_hz = 8_000.0_f32;
    bad_nyquist.high_shelf_freq_hz = 4_000.0_f32;
    assert_eq!(
        bad_nyquist.validate(),
        Err(ParallelNycError::NyquistExceeded)
    );
    assert!(
        ParallelNycError::NyquistExceeded
            .message_zh()
            .contains("奈奎斯特")
    );

    assert!(
        ParallelNycError::MismatchedBufferLength
            .message_zh()
            .contains("缓冲区")
    );
}

#[test]
fn smash_compressor_curve_reduces_gain_above_threshold() {
    let cfg = ParallelNycConfig {
        threshold_db: -20.0_f32,
        ratio: 10.0_f32,
        knee_db: 0.0_f32,
        ..ParallelNycConfig::default()
    };
    let dsp = ParallelNycSmashBusDsp::new(cfg);
    assert!(dsp.is_ok());
    let dsp = match dsp {
        Ok(d) => d,
        Err(_) => return,
    };

    assert!(approx_eq(
        dsp.compute_curve_gain_db(-30.0_f32),
        0.0_f32,
        1.0e-4_f32
    ));
    assert!(approx_eq(
        dsp.compute_curve_gain_db(-20.0_f32),
        0.0_f32,
        1.0e-4_f32
    ));
    assert!(approx_eq(
        dsp.compute_curve_gain_db(-10.0_f32),
        -9.0_f32,
        1.0e-2_f32
    ));
    assert!(approx_eq(
        dsp.compute_curve_gain_db(0.0_f32),
        -18.0_f32,
        1.0e-2_f32
    ));
}

#[test]
fn soft_knee_curve_is_monotonic_and_smooth() {
    let cfg = ParallelNycConfig {
        threshold_db: -24.0_f32,
        ratio: 8.0_f32,
        knee_db: 8.0_f32,
        ..ParallelNycConfig::default()
    };
    let dsp = match ParallelNycSmashBusDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let gr_below = dsp.compute_curve_gain_db(-30.0_f32);
    let gr_mid = dsp.compute_curve_gain_db(-24.0_f32);
    let gr_above = dsp.compute_curve_gain_db(-10.0_f32);
    assert!(approx_eq(gr_below, 0.0_f32, 1.0e-4_f32));
    assert!(gr_mid < 0.0_f32);
    assert!(gr_above < gr_mid);
}

#[test]
fn smiley_curve_boosts_low_and_high_over_mid() {
    let cfg = ParallelNycConfig {
        low_shelf_freq_hz: 120.0_f32,
        low_shelf_gain_db: 6.0_f32,
        high_shelf_freq_hz: 8_000.0_f32,
        high_shelf_gain_db: 5.5_f32,
        smiley_eq_enabled: true,
        ..ParallelNycConfig::default()
    };
    let dsp = match ParallelNycSmashBusDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let low_db = dsp.preview_smiley_gain_db(40.0_f32);
    let mid_db = dsp.preview_smiley_gain_db(1_000.0_f32);
    let high_db = dsp.preview_smiley_gain_db(16_000.0_f32);
    assert!(low_db > mid_db + 3.0_f32);
    assert!(high_db > mid_db + 3.0_f32);
    assert!(approx_eq(mid_db, 0.0_f32, 0.8_f32));
}

#[test]
fn parallel_blend_zero_passes_dry_signal() {
    let cfg = ParallelNycConfig {
        blend: 0.0_f32,
        output_gain_db: 0.0_f32,
        wet_solo: false,
        ..ParallelNycConfig::default()
    };
    let mut dsp = match ParallelNycSmashBusDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let (l, r) = dsp.process_frame(0.35_f32, -0.42_f32);
    assert!(approx_eq(l, 0.35_f32, 1.0e-5_f32));
    assert!(approx_eq(r, -0.42_f32, 1.0e-5_f32));
}

#[test]
fn wet_solo_and_compression_apply_gain_reduction_and_stay_bounded() {
    let cfg = ParallelNycConfig {
        sample_rate_hz: 48_000.0_f32,
        threshold_db: -28.0_f32,
        ratio: 12.0_f32,
        attack_ms: 0.5_f32,
        release_ms: 80.0_f32,
        makeup_db: 12.0_f32,
        wet_solo: true,
        smiley_eq_enabled: true,
        ..ParallelNycConfig::default()
    };
    let mut dsp = match ParallelNycSmashBusDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let mut i = 0_usize;
    while i < 512 {
        let phase = (i as f32) * 2.0_f32 * core::f32::consts::PI * 220.0_f32 / 48_000.0_f32;
        left[i] = sin_f32(phase) * 0.7_f32;
        right[i] = cos_f32(phase) * 0.7_f32;
        i += 1;
    }

    let res = dsp.process_block_in_place(&mut left, &mut right);
    assert!(res.is_ok());
    let metrics = match res {
        Ok(m) => m,
        Err(_) => return,
    };

    assert_eq!(metrics.processed_frames, 512);
    assert!(metrics.max_gain_reduction_db < -3.0_f32);
    assert!(metrics.output_peak_linear <= 1.0_f32);
    for s in left.iter().chain(right.iter()) {
        assert!(s.is_finite());
        assert!(abs_f32(*s) <= 1.0_f32);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let mut dsp = match ParallelNycSmashBusDsp::new(ParallelNycConfig::default()) {
        Ok(d) => d,
        Err(_) => return,
    };

    let (l1, r1) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert!(l1.is_finite());
    assert!(r1.is_finite());

    let (l2, r2) = dsp.process_frame(0.1_f32, -0.1_f32);
    assert!(l2.is_finite());
    assert!(r2.is_finite());
}

#[test]
fn interleaved_and_mismatched_buffer_checks_work() {
    let mut dsp = match ParallelNycSmashBusDsp::new(ParallelNycConfig::default()) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut odd = [0.1_f32, 0.2_f32, 0.3_f32];
    assert_eq!(
        dsp.process_interleaved_in_place(&mut odd),
        Err(ParallelNycError::MismatchedBufferLength)
    );

    let mut l = [0.1_f32, 0.2_f32];
    let mut r = [0.1_f32];
    assert_eq!(
        dsp.process_block_in_place(&mut l, &mut r),
        Err(ParallelNycError::MismatchedBufferLength)
    );

    let mut stereo = [0.25_f32, -0.25_f32, 0.5_f32, -0.5_f32];
    let res = dsp.process_interleaved_in_place(&mut stereo);
    assert!(res.is_ok());
    assert_eq!(dsp.metrics().processed_frames, 2);

    dsp.reset();
    assert_eq!(dsp.metrics().processed_frames, 0);
}
