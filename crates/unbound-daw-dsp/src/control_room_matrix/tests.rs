use std::f64::consts::{FRAC_1_SQRT_2, PI};

use assert_no_alloc::assert_no_alloc;

use super::{
    BandSoloMode, CUE_BUS_COUNT, ChannelCheckMode, ControlRoomBlockInput, ControlRoomBlockOutput,
    ControlRoomMatrixConfig, ControlRoomMatrixProcessor, ControlRoomSampleInput, CueBusConfig,
    HARD_SAFETY_CEILING_LINEAR, KScaleMode, KSystemMeter, LR4_CROSSOVER_HIGH_HZ,
    LR4_CROSSOVER_LOW_HZ, LR4_CROSSOVER_MID_HZ, Lr4BandSoloProcessor, MonitorSlotId,
    db_to_linear_f64,
};

const SAMPLE_RATE_48K: f64 = 48_000.0;

fn sine_sample(freq_hz: f64, sample_index: usize, sample_rate_hz: f64) -> f64 {
    (2.0 * PI * freq_hz * (sample_index as f64) / sample_rate_hz).sin()
}

fn measure_steady_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&v| v * v).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

#[test]
fn test_15ms_clickless_monitor_slot_switch_and_trim_compensation() {
    let mut cfg = ControlRoomMatrixConfig {
        active_slot: MonitorSlotId::SpeakerA,
        ..ControlRoomMatrixConfig::default()
    };
    cfg.slots[MonitorSlotId::SpeakerA.index()].trim_db = 0.0;
    cfg.slots[MonitorSlotId::SpeakerB.index()].trim_db = -6.0;
    cfg.slots[MonitorSlotId::SpeakerC.index()].trim_db = 3.0;
    cfg.slots[MonitorSlotId::Headphones.index()].trim_db = 0.0;

    let mut proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, cfg);

    let warmup = 480;
    let switch_window = 1_200;
    let mut outputs = Vec::with_capacity(warmup + switch_window);
    let mut slot_a_out = Vec::with_capacity(switch_window);
    let mut slot_b_out = Vec::with_capacity(switch_window);

    for n in 0..warmup {
        let s = sine_sample(1_000.0, n, SAMPLE_RATE_48K) as f32;
        let out = proc.process_sample(ControlRoomSampleInput {
            master: (s, s),
            ..ControlRoomSampleInput::default()
        });
        outputs.push(f64::from(out.main_out.0));
    }

    cfg.active_slot = MonitorSlotId::SpeakerB;
    proc.apply_config(cfg);

    let mut max_second_diff_excess = 0.0_f64;
    let omega = 2.0 * PI * 1_000.0 / SAMPLE_RATE_48K;
    let pure_sine_max_second_diff = 2.0 * (1.0 - omega.cos());

    for k in 0..switch_window {
        let n = warmup + k;
        let s = sine_sample(1_000.0, n, SAMPLE_RATE_48K) as f32;
        let out = proc.process_sample(ControlRoomSampleInput {
            master: (s, s),
            ..ControlRoomSampleInput::default()
        });
        let y = f64::from(out.main_out.0);
        outputs.push(y);
        slot_a_out.push(f64::from(out.slot_outs[MonitorSlotId::SpeakerA.index()].0));
        slot_b_out.push(f64::from(out.slot_outs[MonitorSlotId::SpeakerB.index()].0));

        let len = outputs.len();
        if len >= 3 {
            let d2 = (outputs[len - 1] - 2.0 * outputs[len - 2] + outputs[len - 3]).abs();
            let excess = (d2 - pure_sine_max_second_diff).max(0.0);
            if excess > max_second_diff_excess {
                max_second_diff_excess = excess;
            }
        }
    }

    assert!(
        max_second_diff_excess <= 1e-4,
        "slot switch click artifact too high: {max_second_diff_excess}"
    );

    let post_ramp_a_peak = slot_a_out[740..]
        .iter()
        .fold(0.0_f64, |acc, &v| acc.max(v.abs()));
    assert!(
        post_ramp_a_peak <= 1e-6,
        "old slot A should be silent after 15ms ramp: {post_ramp_a_peak}"
    );

    let post_ramp_b_rms = measure_steady_rms(&slot_b_out[740..]);
    let expected_b_rms = FRAC_1_SQRT_2 * db_to_linear_f64(-6.0);
    let b_err_db = (20.0 * (post_ramp_b_rms / expected_b_rms).log10()).abs();
    assert!(
        b_err_db <= 0.05,
        "slot B -6 dB trim mismatch: {b_err_db} dB"
    );

    let mut equal_trim_cfg = ControlRoomMatrixConfig::default();
    let mut equal_proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, equal_trim_cfg);
    equal_trim_cfg.active_slot = MonitorSlotId::Headphones;
    equal_proc.apply_config(equal_trim_cfg);
    let mut max_equal_switch_err = 0.0_f64;
    for n in 0..960 {
        let s = sine_sample(1_000.0, n, SAMPLE_RATE_48K) as f32;
        let out = equal_proc.process_sample(ControlRoomSampleInput {
            master: (s, s),
            ..ControlRoomSampleInput::default()
        });
        let err = (f64::from(out.main_out.0) - f64::from(s)).abs();
        if err > max_equal_switch_err {
            max_equal_switch_err = err;
        }
    }
    assert!(
        max_equal_switch_err <= 1e-6,
        "equal-trim slot switch should be transparent: {max_equal_switch_err}"
    );
}

#[test]
fn test_dim_mute_15ms_convergence_and_channel_check_modes() {
    let mut cfg = ControlRoomMatrixConfig {
        dim_amount_db: -20.0,
        ..ControlRoomMatrixConfig::default()
    };
    let mut proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, cfg);

    cfg.dim_active = true;
    proc.apply_config(cfg);

    let target_dim = db_to_linear_f64(-20.0);
    let threshold_95 = 1.0 - 0.95 * (1.0 - target_dim);
    let mut reach_sample = None;

    for n in 0..2_400 {
        let out = proc.process_sample(ControlRoomSampleInput {
            master: (1.0, 1.0),
            ..ControlRoomSampleInput::default()
        });
        if reach_sample.is_none() && f64::from(out.main_out.0) <= threshold_95 {
            reach_sample = Some(n + 1);
        }
    }

    let reach_ms = (reach_sample.unwrap_or(0) as f64) * 1_000.0 / SAMPLE_RATE_48K;
    assert!(
        (13.0..=17.0).contains(&reach_ms),
        "dim 95% convergence time out of 15ms +/- 2ms window: {reach_ms} ms"
    );

    cfg.mute_active = true;
    proc.apply_config(cfg);
    let mut last_muted = 1.0_f32;
    for _ in 0..4_800 {
        let out = proc.process_sample(ControlRoomSampleInput {
            master: (1.0, 1.0),
            ..ControlRoomSampleInput::default()
        });
        last_muted = out.main_out.0;
    }
    assert_eq!(last_muted, 0.0, "muted output must snap cleanly to 0.0");

    let mut check_cfg = ControlRoomMatrixConfig::default();
    let mut check_proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, check_cfg);

    struct ChannelCheckCase {
        mode: ChannelCheckMode,
        input_lr: (f32, f32),
        expected_lr: (f64, f64),
    }

    let cases = [
        ChannelCheckCase {
            mode: ChannelCheckMode::Stereo,
            input_lr: (0.8, -0.4),
            expected_lr: (0.8, -0.4),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::MonoSum,
            input_lr: (0.8, 0.2),
            expected_lr: (FRAC_1_SQRT_2 * 1.0, FRAC_1_SQRT_2 * 1.0),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::SideDiff,
            input_lr: (0.6, 0.6),
            expected_lr: (0.0, 0.0),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::SideDiff,
            input_lr: (0.5, -0.5),
            expected_lr: (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::LeftOnly,
            input_lr: (0.7, -0.3),
            expected_lr: (0.7, 0.7),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::RightOnly,
            input_lr: (0.7, -0.3),
            expected_lr: (-0.3, -0.3),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::PolarityInvertLeft,
            input_lr: (0.7, -0.3),
            expected_lr: (-0.7, -0.3),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::PolarityInvertRight,
            input_lr: (0.7, -0.3),
            expected_lr: (0.7, 0.3),
        },
        ChannelCheckCase {
            mode: ChannelCheckMode::SwapLR,
            input_lr: (0.7, -0.3),
            expected_lr: (-0.3, 0.7),
        },
    ];

    for case in &cases {
        check_cfg.channel_check = case.mode;
        check_proc.apply_config(check_cfg);
        let mut last = (0.0_f32, 0.0_f32);
        for _ in 0..900 {
            let out = check_proc.process_sample(ControlRoomSampleInput {
                master: case.input_lr,
                ..ControlRoomSampleInput::default()
            });
            last = out.main_out;
        }
        assert!(
            (f64::from(last.0) - case.expected_lr.0).abs() <= 1e-5
                && (f64::from(last.1) - case.expected_lr.1).abs() <= 1e-5,
            "channel check {:?} mismatch: got {last:?}, expected {:?}",
            case.mode,
            case.expected_lr
        );
    }
}

#[test]
fn test_lr4_four_band_sum_flatness_and_24db_octave_slope() {
    let test_freqs_hz = [
        20.0, 30.0, 50.0, 80.0, 120.0, 180.0, 250.0, 400.0, 600.0, 800.0, 1_100.0, 1_600.0,
        2_400.0, 3_200.0, 4_000.0, 5_500.0, 8_000.0, 11_000.0, 14_000.0, 17_000.0, 20_000.0,
    ];

    let mut max_flatness_err_db = 0.0_f64;
    for &freq in &test_freqs_hz {
        let mut xover = Lr4BandSoloProcessor::new(SAMPLE_RATE_48K, BandSoloMode::FullRange);
        let settle = 9_600;
        let measure = 4_800;
        let mut in_buf = Vec::with_capacity(measure);
        let mut sum_buf = Vec::with_capacity(measure);

        for n in 0..(settle + measure) {
            let s = sine_sample(freq, n, SAMPLE_RATE_48K);
            let bands = xover.split_bands(s, s);
            let sum = bands[0].0 + bands[1].0 + bands[2].0 + bands[3].0;
            if n >= settle {
                in_buf.push(s);
                sum_buf.push(sum);
            }
        }

        let in_rms = measure_steady_rms(&in_buf);
        let sum_rms = measure_steady_rms(&sum_buf);
        let err_db = (20.0 * (sum_rms / in_rms).log10()).abs();
        if err_db > max_flatness_err_db {
            max_flatness_err_db = err_db;
        }
        assert!(
            err_db <= 0.05,
            "LR4 4-band sum flatness exceeded +/-0.05 dB at {freq} Hz: {err_db} dB"
        );
    }

    assert!(
        max_flatness_err_db <= 0.05,
        "max LR4 flatness error: {max_flatness_err_db} dB"
    );

    let measure_band_gain_db = |band_idx: usize, freq_hz: f64| -> f64 {
        let mut xover = Lr4BandSoloProcessor::new(SAMPLE_RATE_48K, BandSoloMode::FullRange);
        let settle = 9_600;
        let measure = 4_800;
        let mut in_buf = Vec::with_capacity(measure);
        let mut band_buf = Vec::with_capacity(measure);
        for n in 0..(settle + measure) {
            let s = sine_sample(freq_hz, n, SAMPLE_RATE_48K);
            let bands = xover.split_bands(s, s);
            if n >= settle {
                in_buf.push(s);
                band_buf.push(bands[band_idx].0);
            }
        }
        20.0 * (measure_steady_rms(&band_buf) / measure_steady_rms(&in_buf)).log10()
    };

    let sub_at_xover = measure_band_gain_db(0, LR4_CROSSOVER_LOW_HZ);
    assert!(
        (sub_at_xover + 6.02).abs() <= 0.25,
        "Sub band at 120 Hz should be ~ -6 dB, got {sub_at_xover} dB"
    );

    let sub_at_240 = measure_band_gain_db(0, LR4_CROSSOVER_LOW_HZ * 2.0);
    assert!(
        (sub_at_240 + 24.61).abs() <= 0.5,
        "Sub attenuation at 1 octave above 120 Hz should be ~ -24.6 dB, got {sub_at_240} dB"
    );

    let sub_at_480 = measure_band_gain_db(0, LR4_CROSSOVER_LOW_HZ * 4.0);
    let sub_slope = sub_at_240 - sub_at_480;
    assert!(
        (23.5..=25.0).contains(&sub_slope),
        "Sub stopband slope should be ~24 dB/oct (with 800 Hz cascade), got {sub_slope} dB/oct"
    );

    let mid_at_xover = measure_band_gain_db(1, LR4_CROSSOVER_MID_HZ);
    assert!(
        (mid_at_xover + 6.02).abs() <= 0.25,
        "LowMid at 800 Hz should be ~ -6 dB, got {mid_at_xover} dB"
    );

    let air_at_xover = measure_band_gain_db(3, LR4_CROSSOVER_HIGH_HZ);
    assert!(
        (air_at_xover + 6.02).abs() <= 0.25,
        "Air at 4000 Hz should be ~ -6 dB, got {air_at_xover} dB"
    );

    let air_at_2000 = measure_band_gain_db(3, LR4_CROSSOVER_HIGH_HZ * 0.5);
    assert!(
        (air_at_2000 + 25.4).abs() <= 0.5,
        "Air attenuation at 1 octave below 4000 Hz should be ~ -25.4 dB, got {air_at_2000} dB"
    );

    let mut bypass = Lr4BandSoloProcessor::new(SAMPLE_RATE_48K, BandSoloMode::FullRange);
    for n in 0..512 {
        let s = sine_sample(1_234.0, n, SAMPLE_RATE_48K);
        let (l, r) = bypass.process_sample(s, -s);
        assert_eq!(l, s);
        assert_eq!(r, -s);
    }
}

#[test]
fn test_four_cue_buses_and_talkback_ducking_routing() {
    let mut cfg = ControlRoomMatrixConfig {
        active_slot: MonitorSlotId::SpeakerA,
        dim_active: false,
        dim_amount_db: -18.0,
        ..ControlRoomMatrixConfig::default()
    };

    cfg.cues[0] = CueBusConfig {
        enabled: true,
        level_db: 0.0,
        wet_mix: 0.0,
        click_level_db: -80.0,
        receive_talkback: true,
        mute: false,
        solo: false,
    };
    cfg.cues[1] = CueBusConfig {
        enabled: true,
        level_db: 0.0,
        wet_mix: 1.0,
        click_level_db: -80.0,
        receive_talkback: true,
        mute: false,
        solo: false,
    };
    cfg.cues[2] = CueBusConfig {
        enabled: true,
        level_db: 0.0,
        wet_mix: 0.5,
        click_level_db: -6.0,
        receive_talkback: true,
        mute: false,
        solo: false,
    };
    cfg.cues[3] = CueBusConfig {
        enabled: true,
        level_db: 0.0,
        wet_mix: 0.0,
        click_level_db: -80.0,
        receive_talkback: false,
        mute: false,
        solo: false,
    };

    cfg.talkback.active = false;
    cfg.talkback.cue_target_mask = 0b1101;
    cfg.talkback.talkback_dim_db = -20.0;
    cfg.talkback.cue_duck_db = -12.0;
    cfg.talkback.talkback_gain_db = 0.0;

    let mut proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, cfg);

    let sample_in = ControlRoomSampleInput {
        master: (0.4, 0.4),
        cue_sends: [(0.1, 0.1), (0.6, 0.6), (0.4, 0.4), (0.2, 0.2)],
        click: (0.2, 0.2),
        talkback_mic: 0.25,
    };

    let mut steady = proc.process_sample(sample_in);
    for _ in 0..2_400 {
        steady = proc.process_sample(sample_in);
    }

    assert!((steady.cue_outs[0].0 - 0.4).abs() <= 1e-4);
    assert!((steady.cue_outs[1].0 - 0.6).abs() <= 1e-4);
    let expected_cue2 = 0.4 * FRAC_1_SQRT_2 + 0.4 * FRAC_1_SQRT_2 + 0.2 * db_to_linear_f64(-6.0);
    assert!((f64::from(steady.cue_outs[2].0) - expected_cue2).abs() <= 1e-4);
    assert!((steady.cue_outs[3].0 - 0.4).abs() <= 1e-4);

    cfg.talkback.active = true;
    proc.apply_config(cfg);

    let mut after_tb = proc.process_sample(sample_in);
    for _ in 0..4_800 {
        after_tb = proc.process_sample(sample_in);
    }

    let duck_lin = db_to_linear_f64(-12.0);
    let expected_cue0_tb = 0.4 * duck_lin + 0.25;
    assert!(
        (f64::from(after_tb.cue_outs[0].0) - expected_cue0_tb).abs() <= 1e-3,
        "Cue 1 should duck -12 dB and receive talkback: got {}, expected {expected_cue0_tb}",
        after_tb.cue_outs[0].0
    );
    assert!(
        (after_tb.cue_outs[1].0 - 0.6).abs() <= 1e-4,
        "Cue 2 masked out of talkback should remain untouched: {}",
        after_tb.cue_outs[1].0
    );
    let expected_cue2_tb = expected_cue2 * duck_lin + 0.25;
    assert!(
        (f64::from(after_tb.cue_outs[2].0) - expected_cue2_tb).abs() <= 1e-3,
        "Cue 3 should duck -12 dB and receive talkback"
    );
    assert!(
        (after_tb.cue_outs[3].0 - 0.4).abs() <= 1e-4,
        "Cue 4 receive_talkback=false must not duck or receive talkback"
    );

    let expected_main_dim = 0.4 * db_to_linear_f64(-20.0);
    assert!(
        (f64::from(after_tb.main_out.0) - expected_main_dim).abs() <= 1e-3,
        "Main speaker should auto-dim by talkback_dim_db: got {}, expected {expected_main_dim}",
        after_tb.main_out.0
    );

    cfg.dim_active = true;
    proc.apply_config(cfg);
    for _ in 0..2_400 {
        after_tb = proc.process_sample(sample_in);
    }
    assert!(
        (f64::from(after_tb.main_out.0) - expected_main_dim).abs() <= 1e-3,
        "Manual dim (-18 dB) and talkback dim (-20 dB) must take min, not stack to -38 dB"
    );

    cfg.active_slot = MonitorSlotId::Headphones;
    cfg.dim_active = false;
    proc.apply_config(cfg);
    for _ in 0..2_400 {
        after_tb = proc.process_sample(sample_in);
    }
    assert!(
        (after_tb.main_out.0 - 0.4).abs() <= 1e-3,
        "Headphones slot must bypass speaker talkback anti-feedback dim"
    );
}

#[test]
fn test_k_system_meter_k12_k14_k20_peak_hold_and_correlation() {
    let mut meter = KSystemMeter::new(SAMPLE_RATE_48K, KScaleMode::K14);
    let amp_minus_14 = db_to_linear_f64(-14.0);

    for n in 0..(48_000 * 4) {
        let s = amp_minus_14 * sine_sample(1_000.0, n, SAMPLE_RATE_48K);
        meter.push_sample(s, s);
    }

    let snap_k14 = meter.snapshot();
    assert!(
        (snap_k14.left_rms_dbfs + 14.0).abs() <= 0.1,
        "0 dBFS sine calibration RMS mismatch: {}",
        snap_k14.left_rms_dbfs
    );
    assert!(
        snap_k14.left_rms_k_db.abs() <= 0.1,
        "K-14 reading for -14 dBFS sine should be ~0 dB: {}",
        snap_k14.left_rms_k_db
    );
    assert!(
        (snap_k14.left_peak_dbfs + 14.0).abs() <= 0.05,
        "Peak reading mismatch: {}",
        snap_k14.left_peak_dbfs
    );
    assert!(
        (snap_k14.correlation - 1.0).abs() <= 0.01,
        "In-phase correlation should be +1.0: {}",
        snap_k14.correlation
    );

    meter.set_scale(KScaleMode::K12);
    let snap_k12 = meter.snapshot();
    assert!(
        (snap_k12.left_rms_k_db + 2.0).abs() <= 0.1,
        "K-12 reading for -14 dBFS sine should be -2.0 dB: {}",
        snap_k12.left_rms_k_db
    );

    meter.set_scale(KScaleMode::K20);
    let snap_k20 = meter.snapshot();
    assert!(
        (snap_k20.left_rms_k_db - 6.0).abs() <= 0.1,
        "K-20 reading for -14 dBFS sine should be +6.0 dB: {}",
        snap_k20.left_rms_k_db
    );

    let peak_before_silence = meter.snapshot().left_peak_dbfs;
    for _ in 0..48_000 {
        meter.push_sample(0.0, 0.0);
    }
    let peak_during_hold = meter.snapshot().left_peak_dbfs;
    assert!(
        (peak_during_hold - peak_before_silence).abs() <= 0.01,
        "Peak hold must stay steady for 1.5s"
    );

    for _ in 0..(48_000 * 2) {
        meter.push_sample(0.0, 0.0);
    }
    let peak_after_fallback = meter.snapshot().left_peak_dbfs;
    assert!(
        peak_after_fallback < peak_before_silence - 15.0,
        "Peak hold must decay at 13.3 dB/s after 1.5s hold: {peak_after_fallback}"
    );

    meter.reset();
    for n in 0..48_000 {
        let s = 0.5 * sine_sample(440.0, n, SAMPLE_RATE_48K);
        meter.push_sample(s, -s);
    }
    assert!(
        (meter.snapshot().correlation + 1.0).abs() <= 0.01,
        "Out-of-phase stereo correlation must be -1.0"
    );
}

#[test]
fn test_denormal_nan_inf_immunity_and_safety_ceiling() {
    let mut cfg = ControlRoomMatrixConfig {
        band_solo: BandSoloMode::LowMid,
        channel_check: ChannelCheckMode::MonoSum,
        ..ControlRoomMatrixConfig::default()
    };
    cfg.talkback.active = true;
    let mut proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, cfg);

    let extreme_inputs = [
        (1e-35_f32, -1e-35_f32, 1e-38_f32),
        (f32::NAN, f32::INFINITY, f32::NEG_INFINITY),
        (100.0_f32, -100.0_f32, 50.0_f32),
        (f32::MIN_POSITIVE * 0.5, -f32::MIN_POSITIVE * 0.5, 0.0),
    ];

    for &(l, r, tb) in &extreme_inputs {
        let out = proc.process_sample(ControlRoomSampleInput {
            master: (l, r),
            cue_sends: [(l, r); CUE_BUS_COUNT],
            click: (l, r),
            talkback_mic: tb,
        });
        assert!(out.main_out.0.is_finite() && out.main_out.1.is_finite());
        assert!(out.main_out.0.abs() <= HARD_SAFETY_CEILING_LINEAR + 1e-5);
        assert!(out.main_out.1.abs() <= HARD_SAFETY_CEILING_LINEAR + 1e-5);
        for &(sl, sr) in &out.slot_outs {
            assert!(sl.is_finite() && sr.is_finite());
            assert!(sl.abs() <= HARD_SAFETY_CEILING_LINEAR + 1e-5);
            assert!(sr.abs() <= HARD_SAFETY_CEILING_LINEAR + 1e-5);
        }
        for &(cl, cr) in &out.cue_outs {
            assert!(cl.is_finite() && cr.is_finite());
            assert!(cl.abs() <= HARD_SAFETY_CEILING_LINEAR + 1e-5);
            assert!(cr.abs() <= HARD_SAFETY_CEILING_LINEAR + 1e-5);
        }
    }

    let mut settled = ControlRoomSampleInput::default();
    let mut last_out = proc.process_sample(settled);
    for _ in 0..9_600 {
        last_out = proc.process_sample(settled);
    }
    settled.talkback_mic = 0.0;
    let _ = settled;
    assert!(last_out.main_out.0.abs() <= 1e-6 && last_out.main_out.1.abs() <= 1e-6);
    let snap = proc.meter_snapshot();
    assert!(snap.left_rms_dbfs.is_finite() && snap.right_rms_dbfs.is_finite());
    assert!(snap.correlation.is_finite());
}

#[test]
fn test_rt_zero_alloc_and_block_vs_offline_determinism() {
    let total_frames = 4_096;
    let mut master_l = vec![0.0_f32; total_frames];
    let mut master_r = vec![0.0_f32; total_frames];
    let mut cue_send_l = [
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
    ];
    let mut cue_send_r = [
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
    ];
    let mut click_l = vec![0.0_f32; total_frames];
    let mut click_r = vec![0.0_f32; total_frames];
    let mut tb_mic = vec![0.0_f32; total_frames];

    for n in 0..total_frames {
        master_l[n] = (0.35 * sine_sample(220.0, n, SAMPLE_RATE_48K)
            + 0.25 * sine_sample(1_760.0, n, SAMPLE_RATE_48K)) as f32;
        master_r[n] = (0.30 * sine_sample(330.0, n, SAMPLE_RATE_48K)
            + 0.20 * sine_sample(5_280.0, n, SAMPLE_RATE_48K)) as f32;
        for bus in 0..CUE_BUS_COUNT {
            let f = 150.0 + (bus as f64) * 190.0;
            let s = (0.2 * sine_sample(f, n, SAMPLE_RATE_48K)) as f32;
            cue_send_l[bus][n] = s;
            cue_send_r[bus][n] = -s;
        }
        click_l[n] = (0.1 * sine_sample(1_000.0, n, SAMPLE_RATE_48K)) as f32;
        click_r[n] = click_l[n];
        tb_mic[n] = (0.15 * sine_sample(500.0, n, SAMPLE_RATE_48K)) as f32;
    }

    let mut base_cfg = ControlRoomMatrixConfig::default();
    base_cfg.cues[0].wet_mix = 0.25;
    base_cfg.cues[1].wet_mix = 0.75;
    base_cfg.cues[2].click_level_db = -12.0;

    let mut offline_proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, base_cfg);
    let mut ref_main_l = vec![0.0_f32; total_frames];
    let mut ref_main_r = vec![0.0_f32; total_frames];
    let mut ref_cue_l = [
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
    ];
    let mut ref_cue_r = [
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
        vec![0.0_f32; total_frames],
    ];

    let apply_stage =
        |proc: &mut ControlRoomMatrixProcessor, cfg: &mut ControlRoomMatrixConfig, frame: usize| {
            if frame == 1_024 {
                cfg.active_slot = MonitorSlotId::SpeakerB;
                cfg.slots[MonitorSlotId::SpeakerB.index()].trim_db = -3.0;
                cfg.band_solo = BandSoloMode::HighMid;
                proc.apply_config(*cfg);
            } else if frame == 2_048 {
                cfg.dim_active = true;
                cfg.channel_check = ChannelCheckMode::MonoSum;
                cfg.talkback.active = true;
                proc.apply_config(*cfg);
            } else if frame == 3_072 {
                cfg.active_slot = MonitorSlotId::Headphones;
                cfg.band_solo = BandSoloMode::FullRange;
                cfg.talkback.active = false;
                proc.apply_config(*cfg);
            }
        };

    let mut offline_cfg = base_cfg;
    for frame in 0..total_frames {
        apply_stage(&mut offline_proc, &mut offline_cfg, frame);
        let out = offline_proc.process_sample(ControlRoomSampleInput {
            master: (master_l[frame], master_r[frame]),
            cue_sends: [
                (cue_send_l[0][frame], cue_send_r[0][frame]),
                (cue_send_l[1][frame], cue_send_r[1][frame]),
                (cue_send_l[2][frame], cue_send_r[2][frame]),
                (cue_send_l[3][frame], cue_send_r[3][frame]),
            ],
            click: (click_l[frame], click_r[frame]),
            talkback_mic: tb_mic[frame],
        });
        ref_main_l[frame] = out.main_out.0;
        ref_main_r[frame] = out.main_out.1;
        for bus in 0..CUE_BUS_COUNT {
            ref_cue_l[bus][frame] = out.cue_outs[bus].0;
            ref_cue_r[bus][frame] = out.cue_outs[bus].1;
        }
    }

    for &block_size in &[32_usize, 64, 128, 256, 512] {
        let mut rt_proc = ControlRoomMatrixProcessor::new(SAMPLE_RATE_48K, base_cfg);
        let mut rt_cfg = base_cfg;
        let mut out_main_l = vec![0.0_f32; total_frames];
        let mut out_main_r = vec![0.0_f32; total_frames];
        let mut out_cue_l0 = vec![0.0_f32; total_frames];
        let mut out_cue_l1 = vec![0.0_f32; total_frames];
        let mut out_cue_l2 = vec![0.0_f32; total_frames];
        let mut out_cue_l3 = vec![0.0_f32; total_frames];
        let mut out_cue_r0 = vec![0.0_f32; total_frames];
        let mut out_cue_r1 = vec![0.0_f32; total_frames];
        let mut out_cue_r2 = vec![0.0_f32; total_frames];
        let mut out_cue_r3 = vec![0.0_f32; total_frames];

        assert_no_alloc(|| {
            let mut offset = 0;
            while offset < total_frames {
                apply_stage(&mut rt_proc, &mut rt_cfg, offset);
                let end = (offset + block_size).min(total_frames);
                let input = ControlRoomBlockInput {
                    master_left: &master_l[offset..end],
                    master_right: &master_r[offset..end],
                    cue_send_left: [
                        &cue_send_l[0][offset..end],
                        &cue_send_l[1][offset..end],
                        &cue_send_l[2][offset..end],
                        &cue_send_l[3][offset..end],
                    ],
                    cue_send_right: [
                        &cue_send_r[0][offset..end],
                        &cue_send_r[1][offset..end],
                        &cue_send_r[2][offset..end],
                        &cue_send_r[3][offset..end],
                    ],
                    click_left: &click_l[offset..end],
                    click_right: &click_r[offset..end],
                    talkback_mic: &tb_mic[offset..end],
                };
                let mut output = ControlRoomBlockOutput {
                    main_left: &mut out_main_l[offset..end],
                    main_right: &mut out_main_r[offset..end],
                    cue_left: [
                        &mut out_cue_l0[offset..end],
                        &mut out_cue_l1[offset..end],
                        &mut out_cue_l2[offset..end],
                        &mut out_cue_l3[offset..end],
                    ],
                    cue_right: [
                        &mut out_cue_r0[offset..end],
                        &mut out_cue_r1[offset..end],
                        &mut out_cue_r2[offset..end],
                        &mut out_cue_r3[offset..end],
                    ],
                };
                let rendered = rt_proc.process_block(&input, &mut output);
                let _ = rt_proc.meter_snapshot();
                offset += rendered;
            }
        });

        let mut max_abs_diff = 0.0_f32;
        for frame in 0..total_frames {
            max_abs_diff = max_abs_diff
                .max((out_main_l[frame] - ref_main_l[frame]).abs())
                .max((out_main_r[frame] - ref_main_r[frame]).abs())
                .max((out_cue_l0[frame] - ref_cue_l[0][frame]).abs())
                .max((out_cue_l1[frame] - ref_cue_l[1][frame]).abs())
                .max((out_cue_l2[frame] - ref_cue_l[2][frame]).abs())
                .max((out_cue_l3[frame] - ref_cue_l[3][frame]).abs())
                .max((out_cue_r0[frame] - ref_cue_r[0][frame]).abs())
                .max((out_cue_r1[frame] - ref_cue_r[1][frame]).abs())
                .max((out_cue_r2[frame] - ref_cue_r[2][frame]).abs())
                .max((out_cue_r3[frame] - ref_cue_r[3][frame]).abs());
        }

        assert!(
            max_abs_diff <= 1e-6,
            "RT block_size={block_size} vs offline determinism drift: {max_abs_diff}"
        );
    }
}
