use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::SampleRate;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::fx_reverb_suite::{
    ReverbAlgorithm, ReverbSuite, ReverbSuiteConfig, ReverbSuiteParams, ShimmerInterval,
    render_reverb_suite_offline,
};
use unbound_daw_dsp::telemetry::{analyze_stereo_slices_detailed, compute_acoustic_delta};

fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|s| s * s).sum();
    (sum / (samples.len() as f64)).sqrt()
}

fn stereo_correlation(left: &[f64], right: &[f64]) -> f64 {
    let n = left.len().min(right.len());
    if n == 0 {
        return 0.0;
    }
    let mut num = 0.0;
    let mut den_l = 0.0;
    let mut den_r = 0.0;
    for i in 0..n {
        num += left[i] * right[i];
        den_l += left[i] * left[i];
        den_r += right[i] * right[i];
    }
    let denom = (den_l * den_r).sqrt();
    if denom <= 1e-18 {
        0.0
    } else {
        (num / denom).clamp(-1.0, 1.0)
    }
}

fn make_impulse_burst(total_frames: usize, burst_frames: usize, sample_rate_hz: f64) -> Vec<f64> {
    let mut buf = vec![0.0_f64; total_frames];
    for (i, sample) in buf.iter_mut().take(burst_frames).enumerate() {
        let t = (i as f64) / sample_rate_hz;
        let env = (1.0 - (i as f64) / (burst_frames as f64)).powi(2);
        let tone = (TAU * 440.0 * t).sin() * 0.55
            + (TAU * 880.0 * t).sin() * 0.25
            + (TAU * 1_760.0 * t).sin() * 0.12;
        *sample = tone * env * 0.65;
    }
    buf
}

#[test]
fn m7_reverb_suite_all_algorithms_impulse_decay_and_stereo_diffusion() {
    let sr = 48_000_u32;
    let config = ReverbSuiteConfig {
        sample_rate_hz: sr,
        smoothing_tau_ms: 15.0,
    };
    let total_frames = 96_000;
    let burst_frames = 2_400;
    let mono_src = make_impulse_burst(total_frames, burst_frames, f64::from(sr));

    for algorithm in [
        ReverbAlgorithm::Plate,
        ReverbAlgorithm::Hall,
        ReverbAlgorithm::Room,
        ReverbAlgorithm::Shimmer,
    ] {
        let params = ReverbSuiteParams {
            algorithm,
            pre_delay_ms: 10.0,
            decay_seconds: 2.2,
            damping_hz: 6_000.0,
            mod_rate_hz: 0.7,
            mod_depth: 0.4,
            freeze: false,
            low_cut_hz: 70.0,
            high_cut_hz: 14_000.0,
            dry_wet: 1.0,
            shimmer_interval: ShimmerInterval::OctaveUp,
            shimmer_mix: 0.45,
            shimmer_feedback_lpf_hz: 5_500.0,
        };

        let mut engine = ReverbSuite::new(config, params).expect("valid config and params");
        let mut out_l = vec![0.0_f64; total_frames];
        let mut out_r = vec![0.0_f64; total_frames];
        engine.process_block(&mono_src, &mono_src, &mut out_l, &mut out_r);

        assert!(
            out_l.iter().chain(out_r.iter()).all(|s| s.is_finite()),
            "{algorithm:?} emitted non-finite output"
        );
        let peak = out_l
            .iter()
            .chain(out_r.iter())
            .fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(
            peak > 0.02 && peak < 2.0,
            "{algorithm:?} peak out of musical bounds: {peak}"
        );

        let early_rms = rms(&out_l[4_800..24_000]);
        let late_rms = rms(&out_l[48_000..84_000]);
        assert!(
            early_rms > 0.002,
            "{algorithm:?} tail energy too low: early_rms={early_rms}"
        );
        assert!(
            late_rms < early_rms,
            "{algorithm:?} tail did not decay: early_rms={early_rms}, late_rms={late_rms}"
        );

        let corr = stereo_correlation(&out_l[4_800..48_000], &out_r[4_800..48_000]);
        assert!(
            corr < 0.88,
            "{algorithm:?} failed stereo decorrelation on mono input: corr={corr}"
        );
    }
}

#[test]
fn m7_reverb_suite_dual_path_offline_vs_realtime_determinism() {
    let sr = 48_000_u32;
    let config = ReverbSuiteConfig {
        sample_rate_hz: sr,
        smoothing_tau_ms: 15.0,
    };
    let total_frames = 12_288;
    let dry_l = make_impulse_burst(total_frames, 3_000, f64::from(sr));
    let dry_r: Vec<f64> = dry_l
        .iter()
        .enumerate()
        .map(|(i, v)| v * if i % 2 == 0 { 0.9 } else { 0.85 })
        .collect();

    for algorithm in [
        ReverbAlgorithm::Plate,
        ReverbAlgorithm::Hall,
        ReverbAlgorithm::Room,
        ReverbAlgorithm::Shimmer,
    ] {
        let params = ReverbSuiteParams {
            algorithm,
            pre_delay_ms: 18.5,
            decay_seconds: 2.8,
            damping_hz: 5_200.0,
            mod_rate_hz: 0.85,
            mod_depth: 0.45,
            freeze: false,
            low_cut_hz: 90.0,
            high_cut_hz: 11_000.0,
            dry_wet: 0.6,
            shimmer_interval: ShimmerInterval::FifthUp,
            shimmer_mix: 0.5,
            shimmer_feedback_lpf_hz: 5_000.0,
        };

        let mut offline_engine = ReverbSuite::new(config, params).expect("offline init");
        let mut off_l = vec![0.0_f64; total_frames];
        let mut off_r = vec![0.0_f64; total_frames];
        offline_engine.process_block(&dry_l, &dry_r, &mut off_l, &mut off_r);

        let mut rt_fixed = ReverbSuite::new(config, params).expect("rt fixed init");
        let mut fixed_l = vec![0.0_f64; total_frames];
        let mut fixed_r = vec![0.0_f64; total_frames];
        let mut pos = 0;
        while pos < total_frames {
            let end = (pos + BLOCK_FRAMES).min(total_frames);
            rt_fixed.process_block(
                &dry_l[pos..end],
                &dry_r[pos..end],
                &mut fixed_l[pos..end],
                &mut fixed_r[pos..end],
            );
            pos = end;
        }

        let mut rt_var = ReverbSuite::new(config, params).expect("rt var init");
        let mut var_l = vec![0.0_f64; total_frames];
        let mut var_r = vec![0.0_f64; total_frames];
        let chunks = [1_usize, 7, 13, 37, 64, 128, 255, 3, 19, 511];
        let mut cursor = 0;
        let mut chunk_idx = 0;
        while cursor < total_frames {
            let len = chunks[chunk_idx % chunks.len()].min(total_frames - cursor);
            rt_var.process_block(
                &dry_l[cursor..cursor + len],
                &dry_r[cursor..cursor + len],
                &mut var_l[cursor..cursor + len],
                &mut var_r[cursor..cursor + len],
            );
            cursor += len;
            chunk_idx += 1;
        }

        let max_diff_fixed = off_l
            .iter()
            .zip(fixed_l.iter())
            .chain(off_r.iter().zip(fixed_r.iter()))
            .fold(0.0_f64, |acc, (a, b)| acc.max((a - b).abs()));
        let max_diff_var = off_l
            .iter()
            .zip(var_l.iter())
            .chain(off_r.iter().zip(var_r.iter()))
            .fold(0.0_f64, |acc, (a, b)| acc.max((a - b).abs()));

        assert!(
            max_diff_fixed <= 1e-6,
            "{algorithm:?} fixed-block parity violated: {max_diff_fixed}"
        );
        assert!(
            max_diff_var <= 1e-6,
            "{algorithm:?} variable-block parity violated: {max_diff_var}"
        );

        offline_engine.reset();
        let mut replay_l = vec![0.0_f64; total_frames];
        let mut replay_r = vec![0.0_f64; total_frames];
        offline_engine.process_block(&dry_l, &dry_r, &mut replay_l, &mut replay_r);
        assert_eq!(
            off_l, replay_l,
            "{algorithm:?} reset determinism failed on L"
        );
        assert_eq!(
            off_r, replay_r,
            "{algorithm:?} reset determinism failed on R"
        );
    }
}

#[test]
fn m7_reverb_suite_realtime_zero_alloc_and_denormal_guard() {
    let config = ReverbSuiteConfig::default();
    let mut params = ReverbSuiteParams {
        algorithm: ReverbAlgorithm::Shimmer,
        dry_wet: 0.75,
        ..ReverbSuiteParams::default()
    };
    let mut engine = ReverbSuite::new(config, params).expect("init");

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let phase = (i as f64) * 0.08;
        in_l[i] = phase.sin() * 0.35;
        in_r[i] = phase.cos() * 0.35;
    }

    let algorithms = [
        ReverbAlgorithm::Plate,
        ReverbAlgorithm::Hall,
        ReverbAlgorithm::Room,
        ReverbAlgorithm::Shimmer,
    ];

    assert_no_alloc(|| {
        for block in 0..64 {
            params.algorithm = algorithms[block % algorithms.len()];
            params.pre_delay_ms = (block as f64 * 3.5) % 250.0;
            params.decay_seconds = 0.5 + (block as f64 * 0.15);
            params.damping_hz = 2_000.0 + (block as f64 * 120.0);
            params.low_cut_hz = 40.0 + (block as f64 * 5.0);
            params.high_cut_hz = 4_000.0 + (block as f64 * 150.0);
            params.freeze = block % 16 >= 8;
            engine.set_params(params);
            let processed = engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
            assert_eq!(processed, BLOCK_FRAMES);
        }

        let bad_l = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-310];
        let bad_r = [f64::NEG_INFINITY, f64::NAN, 1e-315, f64::INFINITY];
        let mut safe_l = [0.0_f64; 4];
        let mut safe_r = [0.0_f64; 4];
        engine.process_block(&bad_l, &bad_r, &mut safe_l, &mut safe_r);
        for s in safe_l.iter().chain(safe_r.iter()) {
            assert!(s.is_finite());
            assert!(*s == 0.0 || s.abs() >= 1e-18);
        }
        engine.reset();
    });
}

#[test]
fn m7_reverb_suite_freeze_retains_tail_and_blocks_dry_injection() {
    let sr = 48_000_u32;
    let config = ReverbSuiteConfig {
        sample_rate_hz: sr,
        smoothing_tau_ms: 15.0,
    };
    let params = ReverbSuiteParams {
        algorithm: ReverbAlgorithm::Hall,
        pre_delay_ms: 4.0,
        decay_seconds: 1.5,
        damping_hz: 6_500.0,
        mod_rate_hz: 0.4,
        mod_depth: 0.2,
        freeze: false,
        low_cut_hz: 40.0,
        high_cut_hz: 16_000.0,
        dry_wet: 1.0,
        ..ReverbSuiteParams::default()
    };

    let excite_frames = 24_000;
    let freeze_frames = 72_000;
    let burst = make_impulse_burst(excite_frames, 8_000, f64::from(sr));
    let silence = vec![0.0_f64; freeze_frames];
    let loud_intruder = vec![0.9_f64; freeze_frames];

    let mut engine_silent = ReverbSuite::new(config, params).expect("init silent");
    let mut engine_intruder = ReverbSuite::new(config, params).expect("init intruder");

    let mut tmp_l = vec![0.0_f64; excite_frames];
    let mut tmp_r = vec![0.0_f64; excite_frames];
    engine_silent.process_block(&burst, &burst, &mut tmp_l, &mut tmp_r);
    engine_intruder.process_block(&burst, &burst, &mut tmp_l, &mut tmp_r);

    engine_silent.set_freeze(true);
    engine_intruder.set_freeze(true);

    let settle_frames = 8_000;
    let settle_silence = vec![0.0_f64; settle_frames];
    let mut settle_l = vec![0.0_f64; settle_frames];
    let mut settle_r = vec![0.0_f64; settle_frames];
    engine_silent.process_block(
        &settle_silence,
        &settle_silence,
        &mut settle_l,
        &mut settle_r,
    );
    engine_intruder.process_block(
        &settle_silence,
        &settle_silence,
        &mut settle_l,
        &mut settle_r,
    );

    let mut hold_l = vec![0.0_f64; freeze_frames];
    let mut hold_r = vec![0.0_f64; freeze_frames];
    engine_silent.process_block(&silence, &silence, &mut hold_l, &mut hold_r);

    let mut intr_l = vec![0.0_f64; freeze_frames];
    let mut intr_r = vec![0.0_f64; freeze_frames];
    engine_intruder.process_block(&loud_intruder, &loud_intruder, &mut intr_l, &mut intr_r);

    let early_hold_rms = rms(&hold_l[12_000..24_000]);
    let late_hold_rms = rms(&hold_l[54_000..66_000]);
    assert!(
        early_hold_rms > 0.005,
        "freeze early energy too low: {early_hold_rms}"
    );
    let retention_ratio = late_hold_rms / early_hold_rms;
    assert!(
        (0.70..=1.30).contains(&retention_ratio),
        "freeze energy did not hold stably: early={early_hold_rms}, late={late_hold_rms}, ratio={retention_ratio}"
    );

    let post_settle_diff = hold_l[48_000..72_000]
        .iter()
        .zip(intr_l[48_000..72_000].iter())
        .fold(0.0_f64, |acc, (a, b)| acc.max((a - b).abs()));
    let intruder_rms = rms(&intr_l[48_000..72_000]);
    assert!(
        intruder_rms < early_hold_rms * 2.0 && post_settle_diff < 0.35,
        "freeze failed to block dry injection: diff={post_settle_diff}, intr_rms={intruder_rms}, hold_rms={early_hold_rms}"
    );
}

#[test]
fn m7_reverb_suite_shimmer_octave_and_fifth_spectral_shift_and_telemetry() {
    let sr = 48_000_u32;
    let sample_rate = SampleRate::new(sr).expect("valid sr");
    let config = ReverbSuiteConfig {
        sample_rate_hz: sr,
        smoothing_tau_ms: 15.0,
    };

    let dry_frames = 24_000;
    let tail_frames = 72_000;
    let mut dry_l = vec![0.0_f32; dry_frames];
    let mut dry_r = vec![0.0_f32; dry_frames];
    for i in 0..dry_frames {
        let t = (i as f64) / f64::from(sr);
        let env = if i < 12_000 {
            (1.0 - (i as f64) / 12_000.0).powi(2)
        } else {
            0.0
        };
        let s = ((TAU * 220.0 * t).sin() * 0.5 * env) as f32;
        dry_l[i] = s;
        dry_r[i] = s;
    }

    let hall_params = ReverbSuiteParams {
        algorithm: ReverbAlgorithm::Hall,
        pre_delay_ms: 8.0,
        decay_seconds: 3.0,
        damping_hz: 7_500.0,
        mod_rate_hz: 0.6,
        mod_depth: 0.3,
        freeze: false,
        low_cut_hz: 60.0,
        high_cut_hz: 14_000.0,
        dry_wet: 1.0,
        shimmer_interval: ShimmerInterval::OctaveUp,
        shimmer_mix: 0.0,
        shimmer_feedback_lpf_hz: 6_000.0,
    };

    let shimmer_octave_params = ReverbSuiteParams {
        algorithm: ReverbAlgorithm::Shimmer,
        shimmer_interval: ShimmerInterval::OctaveUp,
        shimmer_mix: 0.75,
        shimmer_feedback_lpf_hz: 5_500.0,
        ..hall_params
    };

    let shimmer_fifth_params = ReverbSuiteParams {
        algorithm: ReverbAlgorithm::Shimmer,
        shimmer_interval: ShimmerInterval::FifthUp,
        shimmer_mix: 0.75,
        shimmer_feedback_lpf_hz: 5_500.0,
        ..hall_params
    };

    let hall_out = render_reverb_suite_offline(config, hall_params, &dry_l, &dry_r, tail_frames)
        .expect("hall offline");
    let oct_out =
        render_reverb_suite_offline(config, shimmer_octave_params, &dry_l, &dry_r, tail_frames)
            .expect("shimmer octave offline");
    let fifth_out =
        render_reverb_suite_offline(config, shimmer_fifth_params, &dry_l, &dry_r, tail_frames)
            .expect("shimmer fifth offline");

    for (label, out) in [
        ("hall", &hall_out),
        ("shimmer_octave", &oct_out),
        ("shimmer_fifth", &fifth_out),
    ] {
        assert_eq!(out.wet_report.core.nan_inf_count, 0, "{label} had NaN/Inf");
        assert_eq!(
            out.wet_report.core.clip_sample_count, 0,
            "{label} clipped: true_peak={}",
            out.wet_report.true_peak_dbtp
        );
        assert!(
            out.wet_report.true_peak_abs < 0.99,
            "{label} exceeded headroom: {}",
            out.wet_report.true_peak_abs
        );
    }

    let hall_tail = analyze_stereo_slices_detailed(
        &hall_out.left[16_000..],
        &hall_out.right[16_000..],
        sample_rate,
    );
    let oct_tail = analyze_stereo_slices_detailed(
        &oct_out.left[16_000..],
        &oct_out.right[16_000..],
        sample_rate,
    );
    let fifth_tail = analyze_stereo_slices_detailed(
        &fifth_out.left[16_000..],
        &fifth_out.right[16_000..],
        sample_rate,
    );

    let delta_oct_vs_hall = compute_acoustic_delta(&hall_tail, &oct_tail);
    let delta_fifth_vs_hall = compute_acoustic_delta(&hall_tail, &fifth_tail);

    let hall_centroid = hall_tail
        .acoustic_features
        .as_ref()
        .map_or(0.0, |f| f.spectral_centroid_hz);
    let oct_centroid = oct_tail
        .acoustic_features
        .as_ref()
        .map_or(0.0, |f| f.spectral_centroid_hz);
    let fifth_centroid = fifth_tail
        .acoustic_features
        .as_ref()
        .map_or(0.0, |f| f.spectral_centroid_hz);

    assert!(
        oct_centroid > hall_centroid + 80.0,
        "shimmer +12st did not shift spectral centroid upward: hall={hall_centroid}, oct={oct_centroid}"
    );
    assert!(
        fifth_centroid > hall_centroid + 40.0,
        "shimmer +7st did not shift spectral centroid upward: hall={hall_centroid}, fifth={fifth_centroid}"
    );
    let oct_bands = &delta_oct_vs_hall.delta_band_energies;
    let fifth_bands = &delta_fifth_vs_hall.delta_band_energies;
    assert!(
        oct_bands.high_dbfs > oct_bands.low_dbfs + 4.0,
        "shimmer +12st did not tilt high band above low band: delta={delta_oct_vs_hall:?}"
    );
    assert!(
        oct_bands.mid_dbfs > 1.0 || oct_bands.high_dbfs > 1.0,
        "shimmer +12st did not boost upper bands: delta={delta_oct_vs_hall:?}"
    );
    assert!(
        fifth_bands.high_dbfs > fifth_bands.low_dbfs + 3.0,
        "shimmer +7st did not tilt high band above low band: delta={delta_fifth_vs_hall:?}"
    );
    assert!(
        fifth_bands.mid_dbfs > fifth_bands.low_dbfs + 2.0,
        "shimmer +7st did not tilt mid band above low band: delta={delta_fifth_vs_hall:?}"
    );
}
