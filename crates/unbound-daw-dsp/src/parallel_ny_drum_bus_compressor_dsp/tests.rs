use super::*;

fn make_sine_sample(sample_index: usize, freq_hz: f64, sample_rate: f64, amplitude: f64) -> f32 {
    let phase = TWO_PI * freq_hz * (sample_index as f64) / sample_rate;
    let (s, _) = sin_cos_approx(phase);
    (s * amplitude) as f32
}

fn measure_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut idx = 0;
    while idx < samples.len() {
        let v = samples[idx] as f64;
        sum += v * v;
        idx += 1;
    }
    sqrt_approx(sum / (samples.len() as f64))
}

#[test]
fn test_math_helpers_accuracy() {
    assert!(abs_f64(sqrt_approx(4.0) - 2.0) < 1.0e-12);
    assert!(abs_f64(sqrt_approx(2.0) - SQRT_2) < 1.0e-12);
    assert_eq!(sqrt_approx(0.0), 0.0);
    assert_eq!(sqrt_approx(-5.0), 0.0);

    assert!(abs_f64(exp_approx(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_approx(LN_2) - 2.0) < 1.0e-10);
    assert!(abs_f64(ln_approx(1.0)) < 1.0e-12);
    assert!(abs_f64(ln_approx(2.0) - LN_2) < 1.0e-10);

    let lin_m6 = db_to_linear(-6.020599913279624);
    assert!(abs_f64(lin_m6 - 0.5) < 1.0e-5);
    assert!(abs_f64(linear_to_db(0.5) + 6.020599913279624) < 1.0e-4);

    let (s0, c0) = sin_cos_approx(0.0);
    assert!(abs_f64(s0) < 1.0e-12);
    assert!(abs_f64(c0 - 1.0) < 1.0e-12);
    let (s_half, c_half) = sin_cos_approx(HALF_PI);
    assert!(abs_f64(s_half - 1.0) < 1.0e-7);
    assert!(abs_f64(c_half) < 1.0e-7);

    assert!(abs_f64(tanh_soft_clip(0.0)) < 1.0e-12);
    assert!(tanh_soft_clip(1.0) > 0.75 && tanh_soft_clip(1.0) < 0.77);
    assert_eq!(tanh_soft_clip(20.0), 1.0);
    assert_eq!(tanh_soft_clip(-20.0), -1.0);
}

#[test]
fn test_presets_and_validation_boundaries() {
    let p1 = NyDrumBusConfig::default_ny_punch(48_000.0);
    assert_eq!(p1.validate(), Ok(()));
    let p2 = NyDrumBusConfig::classic_smash_bus(44_100.0);
    assert_eq!(p2.validate(), Ok(()));
    let p3 = NyDrumBusConfig::gentle_glue_bus(96_000.0);
    assert_eq!(p3.validate(), Ok(()));

    let mut bad = p1;
    bad.sample_rate = 4_000.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidSampleRate));

    bad = p1;
    bad.threshold_db = 3.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidThresholdDb));

    bad = p1;
    bad.ratio = 0.5;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidRatio));

    bad = p1;
    bad.knee_width_db = 30.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidKneeWidthDb));

    bad = p1;
    bad.attack_ms = 0.01;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidAttackMs));

    bad = p1;
    bad.fast_release_ms = 2.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidFastReleaseMs));

    bad = p1;
    bad.slow_release_ms = 5_000.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidSlowReleaseMs));

    bad = p1;
    bad.fast_release_ms = 400.0;
    bad.slow_release_ms = 100.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::ReleaseOrderInvalid));

    bad = p1;
    bad.auto_release_weight = 1.5;
    assert_eq!(
        bad.validate(),
        Err(NyCompressorError::InvalidAutoReleaseWeight)
    );

    bad = p1;
    bad.sidechain_hpf_hz = 10.0;
    assert_eq!(
        bad.validate(),
        Err(NyCompressorError::InvalidSidechainHpfHz)
    );

    bad = p1;
    bad.sidechain_hpf_q = 4.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidSidechainHpfQ));

    bad = p1;
    bad.tilt_db = 18.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidTiltDb));

    bad = p1;
    bad.tilt_pivot_hz = 100.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidTiltPivotHz));

    bad = p1;
    bad.punch_drive = -0.1;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidPunchDrive));

    bad = p1;
    bad.stereo_link = 2.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidStereoLink));

    bad = p1;
    bad.mix = -0.05;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidMix));

    bad = p1;
    bad.makeup_gain_db = 50.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidMakeupGainDb));

    bad = p1;
    bad.output_trim_db = -40.0;
    assert_eq!(bad.validate(), Err(NyCompressorError::InvalidOutputTrimDb));
}

#[test]
fn test_error_messages_are_non_empty_chinese() {
    let errors = [
        NyCompressorError::InvalidSampleRate,
        NyCompressorError::InvalidThresholdDb,
        NyCompressorError::InvalidRatio,
        NyCompressorError::InvalidKneeWidthDb,
        NyCompressorError::InvalidAttackMs,
        NyCompressorError::InvalidFastReleaseMs,
        NyCompressorError::InvalidSlowReleaseMs,
        NyCompressorError::ReleaseOrderInvalid,
        NyCompressorError::InvalidAutoReleaseWeight,
        NyCompressorError::InvalidSidechainHpfHz,
        NyCompressorError::InvalidSidechainHpfQ,
        NyCompressorError::InvalidTiltDb,
        NyCompressorError::InvalidTiltPivotHz,
        NyCompressorError::InvalidStereoLink,
        NyCompressorError::InvalidMix,
        NyCompressorError::InvalidMakeupGainDb,
        NyCompressorError::InvalidOutputTrimDb,
        NyCompressorError::InvalidPunchDrive,
        NyCompressorError::BufferLengthMismatch,
        NyCompressorError::InterleavedLengthOdd,
    ];
    let mut idx = 0;
    while idx < errors.len() {
        let msg = errors[idx].message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        idx += 1;
    }
}

#[test]
fn test_soft_knee_static_transfer_curve_continuity() {
    let mut cfg = NyDrumBusConfig::default_ny_punch(48_000.0);
    cfg.threshold_db = -20.0;
    cfg.ratio = 4.0;
    cfg.knee_width_db = 8.0;
    let Ok(comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    assert_eq!(comp.compute_static_gain_reduction_db(-25.0), 0.0);
    assert_eq!(comp.compute_static_gain_reduction_db(-24.0), 0.0);

    let at_thresh = comp.compute_static_gain_reduction_db(-20.0);
    assert!(abs_f64(at_thresh - 0.75) < 1.0e-9);

    let above_knee = comp.compute_static_gain_reduction_db(-12.0);
    assert!(abs_f64(above_knee - 6.0) < 1.0e-9);

    let mut prev = 0.0;
    let mut step = -30;
    while step <= 0 {
        let gr = comp.compute_static_gain_reduction_db(step as f64);
        assert!(gr >= prev - 1.0e-12);
        prev = gr;
        step += 1;
    }
}

#[test]
fn test_sidechain_hpf_reduces_sub_bass_pumping() {
    let sr = 48_000.0;
    let mut cfg_hpf = NyDrumBusConfig::default_ny_punch(sr);
    cfg_hpf.threshold_db = -24.0;
    cfg_hpf.ratio = 10.0;
    cfg_hpf.knee_width_db = 0.0;
    cfg_hpf.sidechain_hpf_hz = 220.0;
    cfg_hpf.sidechain_hpf_enabled = true;
    cfg_hpf.detector_topology = DetectorTopology::Peak;

    let mut cfg_flat = cfg_hpf;
    cfg_flat.sidechain_hpf_enabled = false;

    let Ok(mut comp_hpf) = ParallelNyDrumBusCompressor::new(cfg_hpf) else {
        assert!(false);
        return;
    };
    let Ok(mut comp_flat) = ParallelNyDrumBusCompressor::new(cfg_flat) else {
        assert!(false);
        return;
    };

    let mut idx = 0;
    while idx < 2_400 {
        let kick = make_sine_sample(idx, 50.0, sr, 0.8);
        let _ = comp_hpf.process_frame(kick, kick);
        let _ = comp_flat.process_frame(kick, kick);
        idx += 1;
    }

    let gr_hpf = comp_hpf.telemetry().gain_reduction_linked_db;
    let gr_flat = comp_flat.telemetry().gain_reduction_linked_db;
    assert!(gr_flat > 12.0);
    assert!(gr_hpf + 8.0 < gr_flat);
}

#[test]
fn test_program_dependent_auto_release_adapts_to_duration() {
    let sr = 48_000.0;
    let mut cfg = NyDrumBusConfig::default_ny_punch(sr);
    cfg.threshold_db = -24.0;
    cfg.ratio = 10.0;
    cfg.knee_width_db = 2.0;
    cfg.attack_ms = 0.5;
    cfg.fast_release_ms = 20.0;
    cfg.slow_release_ms = 600.0;
    cfg.auto_release_weight = 0.9;
    cfg.sidechain_hpf_enabled = false;
    cfg.release_mode = ReleaseMode::ProgramAuto;
    cfg.detector_topology = DetectorTopology::Peak;

    let Ok(mut short_hit_comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut sustained_comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut idx = 0;
    while idx < 240 {
        let s = make_sine_sample(idx, 1_000.0, sr, 0.9);
        let _ = short_hit_comp.process_frame(s, s);
        idx += 1;
    }
    let short_rel_ms = short_hit_comp.telemetry().effective_release_ms;

    idx = 0;
    while idx < 16_000 {
        let s = make_sine_sample(idx, 1_000.0, sr, 0.9);
        let _ = sustained_comp.process_frame(s, s);
        idx += 1;
    }
    let sustained_rel_ms = sustained_comp.telemetry().effective_release_ms;

    assert!(sustained_rel_ms > short_rel_ms + 80.0);

    idx = 0;
    while idx < 2_400 {
        let _ = short_hit_comp.process_frame(0.0, 0.0);
        let _ = sustained_comp.process_frame(0.0, 0.0);
        idx += 1;
    }

    assert!(
        sustained_comp.telemetry().gain_reduction_linked_db
            > short_hit_comp.telemetry().gain_reduction_linked_db + 2.0
    );
}

#[test]
fn test_stereo_link_zero_vs_full_independence() {
    let sr = 48_000.0;
    let mut cfg_unlinked = NyDrumBusConfig::default_ny_punch(sr);
    cfg_unlinked.threshold_db = -24.0;
    cfg_unlinked.ratio = 8.0;
    cfg_unlinked.stereo_link = 0.0;
    cfg_unlinked.sidechain_hpf_enabled = false;
    cfg_unlinked.detector_topology = DetectorTopology::Peak;

    let mut cfg_linked = cfg_unlinked;
    cfg_linked.stereo_link = 1.0;

    let Ok(mut unlinked) = ParallelNyDrumBusCompressor::new(cfg_unlinked) else {
        assert!(false);
        return;
    };
    let Ok(mut linked) = ParallelNyDrumBusCompressor::new(cfg_linked) else {
        assert!(false);
        return;
    };

    let mut idx = 0;
    while idx < 1_500 {
        let loud_l = make_sine_sample(idx, 1_000.0, sr, 0.85);
        let quiet_r = make_sine_sample(idx, 1_000.0, sr, 0.02);
        let _ = unlinked.process_frame(loud_l, quiet_r);
        let _ = linked.process_frame(loud_l, quiet_r);
        idx += 1;
    }

    let u_tel = unlinked.telemetry();
    let l_tel = linked.telemetry();
    assert!(u_tel.gain_reduction_left_db > 10.0);
    assert!(u_tel.gain_reduction_right_db < 0.5);
    assert!(abs_f64(l_tel.gain_reduction_left_db - l_tel.gain_reduction_right_db) < 1.0e-6);
    assert!(l_tel.gain_reduction_right_db > 10.0);
}

#[test]
fn test_tilt_punch_eq_brightens_highs_and_tames_lows() {
    let sr = 48_000.0;
    let mut cfg = NyDrumBusConfig::default_ny_punch(sr);
    cfg.threshold_db = 0.0;
    cfg.ratio = 1.0;
    cfg.knee_width_db = 0.0;
    cfg.makeup_gain_db = 0.0;
    cfg.output_trim_db = 0.0;
    cfg.punch_drive = 0.0;
    cfg.mix = 1.0;
    cfg.tilt_db = 8.0;
    cfg.tilt_pivot_hz = 1_000.0;

    let Ok(mut low_comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut high_comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut low_out = [0.0_f32; 2_048];
    let mut high_out = [0.0_f32; 2_048];
    let mut idx = 0;
    while idx < 2_048 {
        let lo = make_sine_sample(idx, 120.0, sr, 0.25);
        let hi = make_sine_sample(idx, 6_000.0, sr, 0.25);
        let (ol, _) = low_comp.process_frame(lo, lo);
        let (oh, _) = high_comp.process_frame(hi, hi);
        low_out[idx] = ol;
        high_out[idx] = oh;
        idx += 1;
    }

    let rms_low = measure_rms(&low_out[512..]);
    let rms_high = measure_rms(&high_out[512..]);
    assert!(rms_high > rms_low * 1.8);
}

#[test]
fn test_zero_latency_dry_wet_mix_modes_and_bypass() {
    let sr = 48_000.0;
    let mut cfg = NyDrumBusConfig::default_ny_punch(sr);
    cfg.mix = 0.0;
    cfg.output_trim_db = 0.0;
    cfg.mix_mode = ParallelMixMode::LinearBlend;

    let Ok(mut comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(comp.latency_samples(), 0);

    let (ol, or) = comp.process_frame(0.4, -0.3);
    assert!(abs_f64((ol as f64) - 0.4) < 1.0e-5);
    assert!(abs_f64((or as f64) + 0.3) < 1.0e-5);

    cfg.bypass = true;
    cfg.mix = 1.0;
    cfg.makeup_gain_db = 18.0;
    assert_eq!(comp.update_config(cfg), Ok(()));
    let (bl, br) = comp.process_frame(0.25, -0.5);
    assert!(abs_f64((bl as f64) - 0.25) < 1.0e-6);
    assert!(abs_f64((br as f64) + 0.5) < 1.0e-6);
    assert_eq!(comp.telemetry().gain_reduction_linked_db, 0.0);

    let mut cfg_add = NyDrumBusConfig::default_ny_punch(sr);
    cfg_add.threshold_db = 0.0;
    cfg_add.ratio = 1.0;
    cfg_add.tilt_db = 0.0;
    cfg_add.punch_drive = 0.0;
    cfg_add.makeup_gain_db = 0.0;
    cfg_add.output_trim_db = 0.0;
    cfg_add.mix = 0.5;
    cfg_add.mix_mode = ParallelMixMode::NyAdditive;
    let Ok(mut comp_add) = ParallelNyDrumBusCompressor::new(cfg_add) else {
        assert!(false);
        return;
    };
    let (al, ar) = comp_add.process_frame(0.2, -0.2);
    assert!(abs_f64((al as f64) - 0.3) < 1.0e-5);
    assert!(abs_f64((ar as f64) + 0.3) < 1.0e-5);
}

#[test]
fn test_external_sidechain_and_buffer_apis() {
    let sr = 48_000.0;
    let mut cfg = NyDrumBusConfig::default_ny_punch(sr);
    cfg.threshold_db = -24.0;
    cfg.ratio = 10.0;
    cfg.sidechain_hpf_enabled = false;
    cfg.tilt_db = 0.0;
    cfg.punch_drive = 0.0;
    cfg.makeup_gain_db = 0.0;
    cfg.mix = 1.0;
    cfg.detector_topology = DetectorTopology::Peak;

    let Ok(mut comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left = [0.1_f32; 512];
    let mut right = [0.1_f32; 512];
    let mut sc_l = [0.0_f32; 512];
    let mut sc_r = [0.0_f32; 512];
    let mut idx = 0;
    while idx < 512 {
        let key = make_sine_sample(idx, 1_000.0, sr, 0.9);
        sc_l[idx] = key;
        sc_r[idx] = key;
        idx += 1;
    }

    assert_eq!(
        comp.process_stereo_with_sidechain_in_place(&mut left, &mut right, &sc_l, &sc_r),
        Ok(())
    );
    assert!(comp.telemetry().gain_reduction_linked_db > 10.0);
    assert!(abs_f64(left[511] as f64) < 0.04);

    let mut bad_r = [0.0_f32; 10];
    assert_eq!(
        comp.process_stereo_in_place(&mut left, &mut bad_r),
        Err(NyCompressorError::BufferLengthMismatch)
    );

    let mut odd_interleaved = [0.0_f32; 5];
    assert_eq!(
        comp.process_interleaved_in_place(&mut odd_interleaved),
        Err(NyCompressorError::InterleavedLengthOdd)
    );

    let mut stereo_interleaved = [0.2_f32; 64];
    assert_eq!(
        comp.process_interleaved_in_place(&mut stereo_interleaved),
        Ok(())
    );
}

#[test]
fn test_nan_inf_sanitization_and_reset_determinism() {
    let sr = 48_000.0;
    let cfg = NyDrumBusConfig::default_ny_punch(sr);
    let Ok(mut comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    let (ol, or) = comp.process_frame(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());

    let (ol2, or2) = comp.process_frame(f32::NEG_INFINITY, 1.0e-35_f32);
    assert!(ol2.is_finite());
    assert!(or2.is_finite());

    comp.reset();
    assert_eq!(comp.telemetry().processed_samples, 0);
    assert_eq!(comp.telemetry().gain_reduction_linked_db, 0.0);

    let mut run_a = [0.0_f32; 128];
    let mut run_b = [0.0_f32; 128];
    let mut idx = 0;
    while idx < 128 {
        let s = make_sine_sample(idx, 440.0, sr, 0.7);
        let (l, _) = comp.process_frame(s, s);
        run_a[idx] = l;
        idx += 1;
    }

    comp.reset();
    idx = 0;
    while idx < 128 {
        let s = make_sine_sample(idx, 440.0, sr, 0.7);
        let (l, _) = comp.process_frame(s, s);
        run_b[idx] = l;
        idx += 1;
    }

    idx = 0;
    while idx < 128 {
        assert_eq!(run_a[idx].to_bits(), run_b[idx].to_bits());
        idx += 1;
    }
}

#[test]
fn test_wet_solo_and_sample_rate_change() {
    let mut cfg = NyDrumBusConfig::default_ny_punch(48_000.0);
    cfg.wet_solo = true;
    cfg.mix = 0.0;
    cfg.makeup_gain_db = 12.0;
    cfg.threshold_db = 0.0;
    cfg.ratio = 1.0;
    cfg.tilt_db = 0.0;
    cfg.punch_drive = 0.0;

    let Ok(mut comp) = ParallelNyDrumBusCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    let (wl, wr) = comp.process_frame(0.1, -0.1);
    assert!(abs_f64(wl as f64) > 0.35);
    assert!(abs_f64(wr as f64) > 0.35);

    assert_eq!(comp.set_sample_rate(96_000.0), Ok(()));
    assert_eq!(comp.config().sample_rate, 96_000.0);
    assert_eq!(
        comp.set_sample_rate(1_000.0),
        Err(NyCompressorError::InvalidSampleRate)
    );

    comp.reset_peak_meters();
    assert_eq!(comp.telemetry().input_peak_db, FLOOR_DB);
    assert_eq!(comp.telemetry().output_peak_db, FLOOR_DB);
}
