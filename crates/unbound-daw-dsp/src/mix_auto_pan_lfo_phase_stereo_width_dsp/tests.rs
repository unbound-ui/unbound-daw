use super::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a > b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn test_config_validation_and_zh_messages() {
    let defaults = AutoPanConfig::default();
    assert!(defaults.validate().is_ok());

    let cases = [
        (
            AutoPanConfig {
                sample_rate: 0.0,
                ..defaults
            },
            AutoPanError::InvalidSampleRate,
        ),
        (
            AutoPanConfig {
                rate_hz: 24_000.0,
                ..defaults
            },
            AutoPanError::InvalidRateHz,
        ),
        (
            AutoPanConfig {
                depth: 1.5,
                ..defaults
            },
            AutoPanError::InvalidDepth,
        ),
        (
            AutoPanConfig {
                phase_offset_deg: 361.0,
                ..defaults
            },
            AutoPanError::InvalidPhaseOffset,
        ),
        (
            AutoPanConfig {
                stereo_width: -0.1,
                ..defaults
            },
            AutoPanError::InvalidStereoWidth,
        ),
        (
            AutoPanConfig {
                depth_smoothing_ms: -2.0,
                ..defaults
            },
            AutoPanError::InvalidSmoothingMs,
        ),
        (
            AutoPanConfig {
                initial_phase_turns: f64::NAN,
                ..defaults
            },
            AutoPanError::InvalidInitialPhase,
        ),
        (
            AutoPanConfig {
                output_gain_db: 30.0,
                ..defaults
            },
            AutoPanError::InvalidGainDb,
        ),
    ];

    for (cfg, expected_err) in cases {
        let err = cfg.validate().err();
        assert_eq!(err, Some(expected_err));
        assert!(!expected_err.message_zh().is_empty());
        assert!(!expected_err.to_string().is_empty());
    }
}

#[test]
fn test_trig_and_triangle_waveforms() {
    assert!(close(sin_turns(0.0), 0.0, 1e-10));
    assert!(close(sin_turns(0.25), 1.0, 1e-10));
    assert!(close(sin_turns(0.5), 0.0, 1e-10));
    assert!(close(sin_turns(0.75), -1.0, 1e-10));
    assert!(close(sin_turns(1.25), 1.0, 1e-10));
    assert!(close(sin_turns(-0.25), -1.0, 1e-10));

    assert!(close(cos_turns(0.0), 1.0, 1e-10));
    assert!(close(cos_turns(0.25), 0.0, 1e-10));
    assert!(close(cos_turns(0.5), -1.0, 1e-10));

    assert!(close(triangle_turns(0.0), 0.0, 1e-12));
    assert!(close(triangle_turns(0.125), 0.5, 1e-12));
    assert!(close(triangle_turns(0.25), 1.0, 1e-12));
    assert!(close(triangle_turns(0.5), 0.0, 1e-12));
    assert!(close(triangle_turns(0.75), -1.0, 1e-12));
    assert!(close(triangle_turns(0.875), -0.5, 1e-12));
    assert!(close(eval_lfo(LfoWaveform::Triangle, 2.25), 1.0, 1e-12));
    assert!(close(eval_lfo(LfoWaveform::Sine, 2.25), 1.0, 1e-10));
}

#[test]
fn test_equal_power_gain_conservation() {
    let steps = 40;
    let mut i = 0;
    while i <= steps {
        let pan = -1.0 + 2.0 * (f64::from(i) / f64::from(steps));
        let pair = equal_power_gains(pan);
        assert!(pair.is_ok());
        if let Ok((gl, gr)) = pair {
            let energy = gl * gl + gr * gr;
            assert!(close(energy, 1.0, 1e-9));
        }
        i += 1;
    }

    if let Ok((gl, gr)) = equal_power_gains(0.0) {
        let sqrt_half = 0.707_106_781_186_547_6;
        assert!(close(gl, sqrt_half, 1e-9));
        assert!(close(gr, sqrt_half, 1e-9));
    }

    assert_eq!(
        equal_power_gains(1.1).err(),
        Some(AutoPanError::InvalidPanPosition)
    );
}

#[test]
fn test_stereo_width_and_db_gain() {
    let (ml, mr) = apply_stereo_width(1.0, -1.0, 0.0);
    assert!(close(ml, 0.0, 1e-12));
    assert!(close(mr, 0.0, 1e-12));

    let (nl, nr) = apply_stereo_width(0.8, 0.2, 1.0);
    assert!(close(nl, 0.8, 1e-12));
    assert!(close(nr, 0.2, 1e-12));

    let (wl, wr) = apply_stereo_width(0.8, 0.2, 2.0);
    assert!(close(wl, 1.1, 1e-12));
    assert!(close(wr, -0.1, 1e-12));

    assert!(close(db_to_linear(0.0), 1.0, 1e-12));
    assert!(close(db_to_linear(20.0), 10.0, 1e-9));
    assert!(close(db_to_linear(-20.0), 0.1, 1e-9));
}

#[test]
fn test_depth_smoother_monotonic_convergence() {
    let smoother_res = DepthSmoother::new(0.0, 10.0, 48_000.0);
    assert!(smoother_res.is_ok());
    if let Ok(mut smoother) = smoother_res {
        assert!(smoother.set_target(1.0).is_ok());
        let mut prev = smoother.current();
        let mut n = 0;
        while n < 4800 {
            let cur = smoother.next_sample();
            assert!(cur >= prev);
            assert!(cur <= 1.0);
            prev = cur;
            n += 1;
        }
        assert!(smoother.current() > 0.9999);
        assert!(close(smoother.target(), 1.0, 1e-12));
        assert!(smoother.snap_to(0.25).is_ok());
        assert!(close(smoother.current(), 0.25, 1e-12));
    }
}

#[test]
fn test_processor_phase_offset_and_equal_power_lock() {
    let cfg = AutoPanConfig {
        sample_rate: 48_000.0,
        rate_hz: 100.0,
        depth: 1.0,
        phase_offset_deg: 0.0,
        stereo_width: 1.0,
        depth_smoothing_ms: 0.0,
        waveform: LfoWaveform::Sine,
        output_gain_db: 0.0,
        initial_phase_turns: 0.0,
        bypass: false,
    };
    let proc_res = AutoPanProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc_unit) = proc_res {
        let mut frame = 0;
        while frame < 480 {
            let out = proc_unit.process_frame(1.0, 1.0);
            assert!(out.is_ok());
            if let Ok((ol, or)) = out {
                assert!(close(ol * ol + or * or, 1.0, 1e-9));
            }
            frame += 1;
        }
        let snap = proc_unit.snapshot();
        assert_eq!(snap.processed_frames, 480);
        assert!(close(snap.left_pan, snap.right_pan, 1e-12));

        assert!(proc_unit.set_phase_offset_deg(180.0).is_ok());
        assert!(proc_unit.process_frame(1.0, 1.0).is_ok());
        let snap_inv = proc_unit.snapshot();
        assert!(close(snap_inv.left_pan, -snap_inv.right_pan, 1e-9));
    }
}

#[test]
fn test_processor_blocks_bypass_and_errors() {
    let proc_res = AutoPanProcessor::new(AutoPanConfig::default());
    assert!(proc_res.is_ok());
    if let Ok(mut proc_unit) = proc_res {
        let mut left = [0.5_f64; 8];
        let mut right = [0.5_f64; 8];
        assert!(proc_unit.process_block(&mut left, &mut right).is_ok());
        assert_eq!(proc_unit.snapshot().processed_frames, 8);

        let mut short_r = [0.5_f64; 4];
        assert_eq!(
            proc_unit.process_block(&mut left, &mut short_r).err(),
            Some(AutoPanError::BufferLengthMismatch)
        );

        let mut lf32 = [0.25_f32; 4];
        let mut rf32 = [-0.25_f32; 4];
        assert!(proc_unit.process_block_f32(&mut lf32, &mut rf32).is_ok());

        let mut inter = [0.5_f32, -0.5_f32, 0.25_f32, -0.25_f32];
        assert!(proc_unit.process_interleaved_f32(&mut inter).is_ok());

        let mut odd = [0.1_f32, 0.2_f32, 0.3_f32];
        assert_eq!(
            proc_unit.process_interleaved_f32(&mut odd).err(),
            Some(AutoPanError::OddInterleavedLength)
        );

        assert_eq!(
            proc_unit.process_frame(f64::NAN, 0.0).err(),
            Some(AutoPanError::NonFiniteInput)
        );

        proc_unit.set_bypass(true);
        let bypassed = proc_unit.process_frame(0.75, -0.25);
        assert!(bypassed.is_ok());
        if let Ok((bl, br)) = bypassed {
            assert!(close(bl, 0.75, 1e-12));
            assert!(close(br, -0.25, 1e-12));
        }

        assert!(proc_unit.set_rate_hz(2.0).is_ok());
        assert!(proc_unit.set_depth(0.8).is_ok());
        assert!(proc_unit.set_depth_immediate(0.2).is_ok());
        assert!(proc_unit.set_stereo_width(1.5).is_ok());
        assert!(proc_unit.set_output_gain_db(-6.0).is_ok());
        proc_unit.set_waveform(LfoWaveform::Triangle);
        let updated = AutoPanConfig {
            rate_hz: 4.0,
            ..proc_unit.config()
        };
        assert!(proc_unit.update_config(updated).is_ok());
        proc_unit.reset();
        assert_eq!(proc_unit.snapshot().processed_frames, 0);
        assert!(close(proc_unit.snapshot().smoothed_depth, 0.2, 1e-12));
    }
}
