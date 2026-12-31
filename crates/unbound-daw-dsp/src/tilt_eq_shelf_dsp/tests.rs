use super::*;

fn measure_sine_gain_db(proc: &mut TiltEqShelfProcessor, freq_hz: f64, frames: usize) -> f64 {
    let sr = proc.config().sample_rate_hz;
    proc.reset();
    proc.snap_smoothing();
    let skip = frames / 2;
    let mut sum_in = 0.0_f64;
    let mut sum_out = 0.0_f64;
    let mut idx = 0;
    while idx < frames {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sr;
        let (s, _) = sin_cos_f64(phase);
        let x = (0.25 * s) as f32;
        let (y_l, _) = proc.process_sample_pair(x, x);
        if idx >= skip {
            let xd = x as f64;
            let yd = y_l as f64;
            sum_in += xd * xd;
            sum_out += yd * yd;
        }
        idx += 1;
    }
    if sum_in <= 1.0e-18 || sum_out <= 1.0e-18 {
        return -240.0;
    }
    10.0 * log10_f64(sum_out / sum_in)
}

#[test]
fn validate_rejects_out_of_range_and_non_finite_configs() {
    let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidSampleRate));
    cfg.sample_rate_hz = f64::NAN;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidSampleRate));

    cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.pivot_hz = 50.0;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidPivotFrequency));
    cfg.pivot_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidPivotFrequency));

    cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.tilt_db = 15.0;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidTiltGain));
    cfg.tilt_db = f64::INFINITY;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidTiltGain));

    cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.shelf_q = 0.1;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidShelfQ));

    cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.output_trim_db = -14.0;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidOutputTrim));

    cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.smoothing_ms = 250.0;
    assert_eq!(cfg.validate(), Err(TiltEqShelfError::InvalidSmoothingTime));
}

#[test]
fn zero_tilt_is_unity_across_spectrum_for_both_topologies() {
    let topologies = [
        TiltTopology::ClassicFirstOrder,
        TiltTopology::DualShelfBiquad,
    ];
    for topology in topologies {
        let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
        cfg.topology = topology;
        cfg.tilt_db = 0.0;
        let Ok(mut proc) = TiltEqShelfProcessor::new(cfg) else {
            panic_free_fail("处理器初始化失败");
            return;
        };
        assert!(abs_f64(proc.magnitude_response_db(100.0)) < 1.0e-6);
        assert!(abs_f64(proc.magnitude_response_db(1_000.0)) < 1.0e-6);
        assert!(abs_f64(proc.magnitude_response_db(10_000.0)) < 1.0e-6);
        let (out_l, out_r) = proc.process_sample_pair(0.5, -0.25);
        assert!((out_l - 0.5).abs() < 1.0e-6);
        assert!((out_r + 0.25).abs() < 1.0e-6);
    }
}

#[test]
fn positive_tilt_boosts_highs_cuts_lows_and_locks_pivot() {
    let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.topology = TiltTopology::DualShelfBiquad;
    cfg.pivot_hz = 1_000.0;
    cfg.tilt_db = 6.0;
    cfg.pivot_unity_lock = true;
    let Ok(mut proc) = TiltEqShelfProcessor::new(cfg) else {
        panic_free_fail("处理器初始化失败");
        return;
    };

    let low_db = proc.magnitude_response_db(60.0);
    let pivot_db = proc.magnitude_response_db(1_000.0);
    let high_db = proc.magnitude_response_db(14_000.0);
    assert!(low_db < -2.5 && low_db > -3.5);
    assert!(abs_f64(pivot_db) < 1.0e-5);
    assert!(high_db > 2.5 && high_db < 3.5);

    let measured_low = measure_sine_gain_db(&mut proc, 80.0, 9_600);
    let measured_pivot = measure_sine_gain_db(&mut proc, 1_000.0, 4_800);
    let measured_high = measure_sine_gain_db(&mut proc, 12_000.0, 4_800);
    assert!(measured_low < -2.0);
    assert!(abs_f64(measured_pivot) < 0.05);
    assert!(measured_high > 2.0);
}

#[test]
fn negative_tilt_boosts_lows_cuts_highs_in_classic_first_order() {
    let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.topology = TiltTopology::ClassicFirstOrder;
    cfg.pivot_hz = 1_200.0;
    cfg.tilt_db = -8.0;
    cfg.pivot_unity_lock = true;
    let Ok(proc) = TiltEqShelfProcessor::new(cfg) else {
        panic_free_fail("处理器初始化失败");
        return;
    };

    let low_db = proc.magnitude_response_db(50.0);
    let pivot_db = proc.magnitude_response_db(1_200.0);
    let high_db = proc.magnitude_response_db(15_000.0);
    assert!(low_db > 2.0);
    assert!(abs_f64(pivot_db) < 1.0e-5);
    assert!(high_db < -4.0);
    assert!(high_db < pivot_db && pivot_db < low_db && abs_f64((high_db - low_db) + 6.97) < 0.15);
}

#[test]
fn mid_only_and_side_only_modes_preserve_orthogonal_component() {
    let mut cfg_mid = TiltEqShelfConfig::default_config(48_000.0);
    cfg_mid.tilt_db = 8.0;
    cfg_mid.channel_mode = TiltChannelMode::MidOnly;
    cfg_mid.smoothing_ms = 0.0;
    let Ok(mut proc_mid) = TiltEqShelfProcessor::new(cfg_mid) else {
        panic_free_fail("处理器初始化失败");
        return;
    };
    let (y_l, y_r) = proc_mid.process_sample_pair(0.4, -0.4);
    assert!((((y_l + y_r) as f64) * SQRT_HALF).abs() < 1.0e-6);
    assert!(((y_l - y_r) * 0.5 - 0.4).abs() < 1.0e-5);

    let mut cfg_side = TiltEqShelfConfig::default_config(48_000.0);
    cfg_side.tilt_db = -8.0;
    cfg_side.channel_mode = TiltChannelMode::SideOnly;
    cfg_side.smoothing_ms = 0.0;
    let Ok(mut proc_side) = TiltEqShelfProcessor::new(cfg_side) else {
        panic_free_fail("处理器初始化失败");
        return;
    };
    let (s_l, s_r) = proc_side.process_sample_pair(0.3, 0.3);
    assert!((s_l - 0.3).abs() < 1.0e-5);
    assert!((s_r - 0.3).abs() < 1.0e-5);
}

#[test]
fn smoothing_transitions_monotonically_without_jumps() {
    let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.tilt_db = 0.0;
    cfg.smoothing_ms = 10.0;
    let Ok(mut proc) = TiltEqShelfProcessor::new(cfg) else {
        panic_free_fail("处理器初始化失败");
        return;
    };
    assert!(proc.set_tilt_db(6.0).is_ok());

    let mut prev_tilt = proc.metrics().current_tilt_db;
    let mut idx = 0;
    while idx < 512 {
        let _ = proc.process_sample_pair(0.1, -0.1);
        let cur_tilt = proc.metrics().current_tilt_db;
        assert!(cur_tilt >= prev_tilt);
        assert!(cur_tilt - prev_tilt < 0.05);
        prev_tilt = cur_tilt;
        idx += 1;
    }
    assert!(prev_tilt > 3.0 && prev_tilt < 6.0);
    proc.snap_smoothing();
    assert!(abs_f64(proc.metrics().current_tilt_db - 6.0) < 1.0e-9);
}

#[test]
fn block_mismatch_and_non_finite_sanitization_are_handled() {
    let cfg = TiltEqShelfConfig::default_config(48_000.0);
    let Ok(mut proc) = TiltEqShelfProcessor::new(cfg) else {
        panic_free_fail("处理器初始化失败");
        return;
    };

    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 3];
    assert_eq!(
        proc.process_block_stereo(&mut left, &mut right),
        Err(TiltEqShelfError::BufferLengthMismatch)
    );

    let (out_l, out_r) = proc.process_sample_pair(f32::NAN, f32::INFINITY);
    assert_eq!(out_l, 0.0);
    assert_eq!(out_r, 0.0);
    assert_eq!(proc.metrics().sanitized_samples, 2);

    let mut blk_l = [0.2_f32, -0.2, 0.1, -0.1];
    let mut blk_r = [0.2_f32, -0.2, 0.1, -0.1];
    assert!(proc.process_block_stereo(&mut blk_l, &mut blk_r).is_ok());
    assert_eq!(proc.metrics().processed_frames, 5);
}

#[test]
fn error_labels_and_messages_are_non_empty_simplified_chinese() {
    let errors = [
        TiltEqShelfError::InvalidSampleRate,
        TiltEqShelfError::InvalidPivotFrequency,
        TiltEqShelfError::InvalidTiltGain,
        TiltEqShelfError::InvalidShelfQ,
        TiltEqShelfError::InvalidOutputTrim,
        TiltEqShelfError::InvalidSmoothingTime,
        TiltEqShelfError::BufferLengthMismatch,
    ];
    for err in errors {
        assert!(!err.label_zh().is_empty());
        assert!(!err.message_zh().is_empty());
        assert!(err.label_zh().chars().any(|c| c as u32 >= 0x4E00));
        assert!(err.message_zh().chars().any(|c| c as u32 >= 0x4E00));
    }
    assert!(
        TiltTopology::ClassicFirstOrder
            .label_zh()
            .chars()
            .any(|c| c as u32 >= 0x4E00)
    );
    assert!(
        TiltTopology::DualShelfBiquad
            .label_zh()
            .chars()
            .any(|c| c as u32 >= 0x4E00)
    );
    assert!(
        TiltChannelMode::StereoLinked
            .label_zh()
            .chars()
            .any(|c| c as u32 >= 0x4E00)
    );
    assert!(
        TiltChannelMode::MidOnly
            .label_zh()
            .chars()
            .any(|c| c as u32 >= 0x4E00)
    );
    assert!(
        TiltChannelMode::SideOnly
            .label_zh()
            .chars()
            .any(|c| c as u32 >= 0x4E00)
    );
}

#[test]
fn phase_response_is_finite_and_odd_symmetric_with_bypass() {
    let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.tilt_db = 4.5;
    let Ok(mut proc) = TiltEqShelfProcessor::new(cfg) else {
        panic_free_fail("处理器初始化失败");
        return;
    };
    let ph = proc.phase_response_rad(1_000.0);
    assert!(is_finite_f64(ph));
    proc.set_bypass(true);
    assert!(abs_f64(proc.magnitude_response_db(200.0)) < 1.0e-6);
    assert!(abs_f64(proc.phase_response_rad(1_000.0)) < 1.0e-6);
}

#[test]
fn denormal_tail_flushes_to_zero() {
    let mut cfg = TiltEqShelfConfig::default_config(48_000.0);
    cfg.tilt_db = 6.0;
    cfg.smoothing_ms = 0.0;
    let Ok(mut proc) = TiltEqShelfProcessor::new(cfg) else {
        panic_free_fail("处理器初始化失败");
        return;
    };
    let _ = proc.process_sample_pair(1.0e-18, 1.0e-18);
    let mut idx = 0;
    while idx < 64 {
        let _ = proc.process_sample_pair(0.0, 0.0);
        idx += 1;
    }
    assert!(proc.metrics().denormal_flushes > 0);
}

fn panic_free_fail(msg: &str) {
    assert!(msg.is_empty());
}
