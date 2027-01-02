use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn matrix_roundtrip_all_modes() {
    let modes = [
        MatrixMode::EqualPower,
        MatrixMode::HalfSum,
        MatrixMode::Pure,
    ];
    for mode in modes {
        let mut cfg = MidSideShelfConfig::neutral(48_000.0);
        cfg.matrix_mode = mode;
        let proc_res = MidSideShelfProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(proc) = proc_res {
            let (m, s) = proc.matrix_encode(0.75, -0.25);
            let (l, r) = proc.matrix_decode(m, s);
            assert!(approx_eq(l, 0.75, 1e-12));
            assert!(approx_eq(r, -0.25, 1e-12));
        }
    }
}

#[test]
fn neutral_config_is_bit_transparent() {
    let cfg = MidSideShelfConfig::neutral(48_000.0);
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut left = [0.5, -0.3, 0.1, 0.9, -0.8];
        let mut right = [-0.2, 0.6, 0.1, -0.4, 0.2];
        let orig_l = left;
        let orig_r = right;
        let res = proc.process_buffer(&mut left, &mut right);
        assert!(res.is_ok());
        for i in 0..left.len() {
            assert!(approx_eq(left[i], orig_l[i], 1e-12));
            assert!(approx_eq(right[i], orig_r[i], 1e-12));
        }
        let tel = proc.telemetry();
        assert_eq!(tel.processed_frames, 5);
        assert!(tel.left_peak > 0.89);
        assert!(tel.right_peak > 0.59);
    }
}

#[test]
fn mid_low_shelf_boosts_low_mono_signal() {
    let mut cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.mid_low = ShelfParams {
        freq_hz: 150.0,
        gain_db: 6.0,
        slope: 1.0,
    };
    cfg.phase_mode = PhaseMode::ZeroGainBypass;
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut sum_sq_in = 0.0;
        let mut sum_sq_out = 0.0;
        let n = 2048;
        for i in 0..n {
            let x = sin_f64(TAU * 40.0 * (i as f64) / 48_000.0);
            let (l, r) = proc.process_frame(x, x);
            if i >= 512 {
                sum_sq_in += x * x;
                sum_sq_out += 0.5 * (l * l + r * r);
            }
        }
        assert!(sum_sq_out > sum_sq_in * 3.0);
        let tel = proc.telemetry();
        assert!(tel.phase_correlation > 0.99);
    }
}

#[test]
fn side_high_shelf_boosts_high_diff_signal() {
    let mut cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.side_high = ShelfParams {
        freq_hz: 4_000.0,
        gain_db: 6.0,
        slope: 1.0,
    };
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut sum_sq_in = 0.0;
        let mut sum_sq_out = 0.0;
        let n = 1024;
        for i in 0..n {
            let x = sin_f64(TAU * 12_000.0 * (i as f64) / 48_000.0);
            let (l, r) = proc.process_frame(x, -x);
            if i >= 256 {
                sum_sq_in += x * x;
                sum_sq_out += 0.5 * (l * l + r * r);
            }
        }
        assert!(sum_sq_out > sum_sq_in * 3.0);
        let tel = proc.telemetry();
        assert!(tel.phase_correlation < -0.99);
    }
}

#[test]
fn matched_allpass_preserves_unity_magnitude_on_side() {
    let mut cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.mid_low = ShelfParams {
        freq_hz: 200.0,
        gain_db: 6.0,
        slope: 1.0,
    };
    cfg.phase_mode = PhaseMode::MatchedAllPass;
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut in_energy = 0.0;
        let mut out_energy = 0.0;
        for i in 0..2048 {
            let x = sin_f64(TAU * 300.0 * (i as f64) / 48_000.0);
            let (l, r) = proc.process_frame(x, -x);
            if i >= 512 {
                in_energy += x * x;
                out_energy += 0.5 * (l * l + r * r);
            }
        }
        let ratio = out_energy / in_energy;
        assert!(approx_eq(ratio, 1.0, 0.05));
    }
}

#[test]
fn width_zero_collapses_to_mono() {
    let mut cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.stereo_width = 0.0;
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let (l, r) = proc.process_frame(0.9, -0.3);
        assert!(approx_eq(l, r, 1e-12));
        assert!(approx_eq(l, 0.3, 1e-12));
    }
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        MidSideShelfProcessor::new(cfg).err(),
        Some(MidSideShelfError::InvalidSampleRate)
    );
    assert!(
        MidSideShelfError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.mid_low.freq_hz = 30_000.0;
    assert_eq!(
        MidSideShelfProcessor::new(cfg).err(),
        Some(MidSideShelfError::InvalidFrequency)
    );

    cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.side_high.gain_db = 30.0;
    assert_eq!(
        MidSideShelfProcessor::new(cfg).err(),
        Some(MidSideShelfError::InvalidGain)
    );

    cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.mid_high.slope = 0.0;
    assert_eq!(
        MidSideShelfProcessor::new(cfg).err(),
        Some(MidSideShelfError::InvalidSlope)
    );

    cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.mid_trim_db = -30.0;
    assert_eq!(
        MidSideShelfProcessor::new(cfg).err(),
        Some(MidSideShelfError::InvalidTrim)
    );

    cfg = MidSideShelfConfig::neutral(48_000.0);
    cfg.stereo_width = 5.0;
    assert_eq!(
        MidSideShelfProcessor::new(cfg).err(),
        Some(MidSideShelfError::InvalidWidth)
    );
}

#[test]
fn buffer_mismatch_returns_error() {
    let cfg = MidSideShelfConfig::neutral(48_000.0);
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut left = [0.0, 1.0];
        let mut right = [0.0];
        assert_eq!(
            proc.process_buffer(&mut left, &mut right),
            Err(MidSideShelfError::BufferLengthMismatch)
        );
    }
}

#[test]
fn reset_clears_telemetry_and_state() {
    let cfg = MidSideShelfConfig::neutral(48_000.0);
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let _ = proc.process_frame(0.8, 0.4);
        assert_eq!(proc.telemetry().processed_frames, 1);
        proc.reset();
        let tel = proc.telemetry();
        assert_eq!(tel.processed_frames, 0);
        assert_eq!(tel.left_peak, 0.0);
        assert_eq!(tel.right_peak, 0.0);
    }
}

#[test]
fn set_config_updates_behavior() {
    let cfg = MidSideShelfConfig::neutral(48_000.0);
    let proc_res = MidSideShelfProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut next = cfg;
        next.mid_trim_db = 6.0;
        let res = proc.set_config(next);
        assert!(res.is_ok());
        let (l, r) = proc.process_frame(0.5, 0.5);
        assert!(l > 0.99);
        assert!(r > 0.99);
    }
}
