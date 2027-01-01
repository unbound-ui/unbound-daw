use super::*;

#[test]
fn test_math_primitives_accuracy() {
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-12);
    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-12);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((db_to_linear(20.0) - 10.0).abs() < 1.0e-10);
    assert!((linear_to_db(10.0) - 20.0).abs() < 1.0e-10);
    assert!((tanh_f64(0.0)).abs() < 1.0e-12);
    assert!((tanh_f64(20.0) - 1.0).abs() < 1.0e-12);
    assert!((tanh_f64(-20.0) + 1.0).abs() < 1.0e-12);
}

#[test]
fn test_validation_and_chinese_errors() {
    let bad_sr = OpticalT4Params {
        sample_rate_hz: 1_000.0,
        ..OpticalT4Params::default()
    };
    match OpticalCompressorT4Cell::new(bad_sr) {
        Err(err) => {
            let msg = format!("{err}");
            assert!(msg.contains("采样率无效"));
        }
        Ok(_) => assert!(false),
    }

    let bad_pr = OpticalT4Params {
        peak_reduction: 150.0,
        ..OpticalT4Params::default()
    };
    match bad_pr.validate() {
        Err(err) => {
            let msg = format!("{err}");
            assert!(msg.contains("peak_reduction"));
            assert!(msg.contains("超出范围"));
        }
        Ok(_) => assert!(false),
    }

    let mut comp = match OpticalCompressorT4Cell::from_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 2];
    match comp.process_block(&mut left, &mut right) {
        Err(err) => {
            let msg = format!("{err}");
            assert!(msg.contains("长度不一致"));
        }
        Ok(_) => assert!(false),
    }
}

#[test]
fn test_dual_stage_program_dependent_memory_release() {
    let mut short_burst_cell = CdSPhotoCell::new(48_000.0);
    for _ in 0..480 {
        let _ = short_burst_cell.process(1.0);
    }
    let short_peak = short_burst_cell.fast_env;
    for _ in 0..14_400 {
        let _ = short_burst_cell.process(0.0);
    }
    let short_after = short_burst_cell.fast_env * FAST_STAGE_WEIGHT
        + short_burst_cell.slow_env * SLOW_STAGE_WEIGHT;

    let mut long_burst_cell = CdSPhotoCell::new(48_000.0);
    for _ in 0..48_000 {
        let _ = long_burst_cell.process(1.0);
    }
    assert!(long_burst_cell.memory_state > short_burst_cell.memory_state);
    for _ in 0..14_400 {
        let _ = long_burst_cell.process(0.0);
    }
    let long_after =
        long_burst_cell.fast_env * FAST_STAGE_WEIGHT + long_burst_cell.slow_env * SLOW_STAGE_WEIGHT;

    assert!(short_peak > 0.0);
    assert!(long_after > short_after * 2.0);
}

#[test]
fn test_el_r37_emphasis_and_mode_switch() {
    let sr = 48_000.0;
    let params_flat = OpticalT4Params {
        sample_rate_hz: sr,
        peak_reduction: 75.0,
        emphasis_r37: 0.0,
        mode: OpticalMode::Compress,
        ..OpticalT4Params::default()
    };
    let params_emph = OpticalT4Params {
        emphasis_r37: 100.0,
        ..params_flat
    };
    let params_limit = OpticalT4Params {
        mode: OpticalMode::Limit,
        ..params_flat
    };

    let mut comp_flat = match OpticalCompressorT4Cell::new(params_flat) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut comp_emph = match OpticalCompressorT4Cell::new(params_emph) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut comp_limit = match OpticalCompressorT4Cell::new(params_limit) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let freq_hz = 6_000.0;
    for i in 0..4_800 {
        let phase = TWO_PI * freq_hz * (i as f64) / sr;
        let sample = (phase.sin() * 0.6) as f32;
        let _ = comp_flat.process_sample(sample, sample);
        let _ = comp_emph.process_sample(sample, sample);
        let _ = comp_limit.process_sample(sample, sample);
    }

    assert!(
        comp_emph.telemetry().max_gain_reduction_db > comp_flat.telemetry().max_gain_reduction_db
    );
    assert!(
        comp_limit.telemetry().max_gain_reduction_db > comp_flat.telemetry().max_gain_reduction_db
    );
}

#[test]
fn test_stereo_link_and_parallel_mix() {
    let linked_params = OpticalT4Params {
        sample_rate_hz: 48_000.0,
        peak_reduction: 80.0,
        stereo_link: 1.0,
        mix: 1.0,
        ..OpticalT4Params::default()
    };
    let unlinked_params = OpticalT4Params {
        stereo_link: 0.0,
        ..linked_params
    };

    let mut linked = match OpticalCompressorT4Cell::new(linked_params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut unlinked = match OpticalCompressorT4Cell::new(unlinked_params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for _ in 0..2_000 {
        let _ = linked.process_sample(0.8, 0.0);
        let _ = unlinked.process_sample(0.8, 0.0);
    }

    assert!(
        (linked.telemetry().gain_reduction_l_db - linked.telemetry().gain_reduction_r_db).abs()
            < 1.0e-9
    );
    assert!(unlinked.telemetry().gain_reduction_l_db > 1.0);
    assert!(unlinked.telemetry().gain_reduction_r_db < 1.0e-6);

    let dry_params = OpticalT4Params {
        mix: 0.0,
        makeup_gain_db: 12.0,
        output_soft_clip: false,
        ..linked_params
    };
    let mut dry_comp = match OpticalCompressorT4Cell::new(dry_params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (out_l, out_r) = dry_comp.process_sample(0.25, -0.5);
    assert!((out_l - 0.25).abs() < 1.0e-6);
    assert!((out_r + 0.5).abs() < 1.0e-6);
}

#[test]
fn test_non_finite_guard_extreme_sr_and_deterministic_reset() {
    let mut comp = match OpticalCompressorT4Cell::new(OpticalT4Params {
        sample_rate_hz: 384_000.0,
        peak_reduction: 65.0,
        makeup_gain_db: 3.0,
        ..OpticalT4Params::default()
    }) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (l1, r1) = comp.process_sample(f32::NAN, f32::INFINITY);
    let (l2, r2) = comp.process_sample(f32::NEG_INFINITY, 0.5);
    assert!(l1.is_finite() && r1.is_finite() && l2.is_finite() && r2.is_finite());

    comp.set_params_realtime(OpticalT4Params {
        sample_rate_hz: f64::NAN,
        peak_reduction: f64::INFINITY,
        makeup_gain_db: -999.0,
        emphasis_r37: f64::NEG_INFINITY,
        stereo_link: 5.0,
        mix: -2.0,
        knee_width_db: 100.0,
        mode: OpticalMode::Limit,
        output_soft_clip: true,
    });
    assert!(comp.params().sample_rate_hz.is_finite());

    let mut comp_det = match OpticalCompressorT4Cell::from_sample_rate(8_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf_a = [0.2_f32, -0.2, 0.7, -0.7, 0.3, -0.3, 0.9, -0.9];
    let mut buf_b = buf_a;
    comp_det.process_stereo_interleaved(&mut buf_a);
    comp_det.reset();
    comp_det.process_stereo_interleaved(&mut buf_b);
    for i in 0..buf_a.len() {
        assert!((buf_a[i] - buf_b[i]).abs() < 1.0e-7);
    }
}
