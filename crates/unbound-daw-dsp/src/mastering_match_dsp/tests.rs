use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;

use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::{
    BiquadCoeffs, MATCH_EQ_BAND_COUNT, MatchDspError, MatchEqBandSpec, MatchEqFilterKind,
    MatchEqProcessor, ReferenceMatchConfig, THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ,
    ThirdOctaveAnalyzer, analyze_reference_match, compute_eq_curve_db, compute_spectrum_delta,
};

fn generate_white_noise_stereo(frames: usize, seed: u64, amplitude: f64) -> (Vec<f64>, Vec<f64>) {
    let mut rng_l = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut rng_r = DeterministicRng::from_seed(RenderSeed::new(seed ^ 0x517C_C1B7_2722_0A95));
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for _ in 0..frames {
        left.push(rng_l.next_f64_bipolar() * amplitude);
        right.push(rng_r.next_f64_bipolar() * amplitude);
    }
    (left, right)
}

fn apply_biquad_offline(signal: &[f64], coeffs: BiquadCoeffs) -> Vec<f64> {
    let mut out = Vec::with_capacity(signal.len());
    let mut z1 = 0.0_f64;
    let mut z2 = 0.0_f64;
    for &x in signal {
        let y = coeffs.b0 * x + z1;
        z1 = coeffs.b1 * x - coeffs.a1 * y + z2;
        z2 = coeffs.b2 * x - coeffs.a2 * y;
        out.push(y);
    }
    out
}

fn band_index_for_freq(target_hz: f64) -> usize {
    let mut best_idx = 0_usize;
    let mut best_diff = f64::INFINITY;
    for (idx, &fc) in THIRD_OCTAVE_CENTERS_HZ.iter().enumerate() {
        let diff = (fc - target_hz).abs();
        if diff < best_diff {
            best_diff = diff;
            best_idx = idx;
        }
    }
    best_idx
}

#[test]
fn spectrum_delta_accuracy_and_match_eq_solver_convergence() -> Result<(), MatchDspError> {
    let sr = 48_000_u32;
    let frames = (sr as usize) * 4;
    let (cur_l, cur_r) = generate_white_noise_stereo(frames, 1001, 0.25);

    let boost_100 = BiquadCoeffs::from_band(
        &MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 100.0,
            gain_db: 4.0,
            q: 1.0,
        },
        f64::from(sr),
    );
    let cut_4k = BiquadCoeffs::from_band(
        &MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 4000.0,
            gain_db: -3.5,
            q: 1.0,
        },
        f64::from(sr),
    );

    let ref_l = apply_biquad_offline(&apply_biquad_offline(&cur_l, boost_100), cut_4k);
    let ref_r = apply_biquad_offline(&apply_biquad_offline(&cur_r, boost_100), cut_4k);

    let config = ReferenceMatchConfig::default();
    let analysis = analyze_reference_match(&cur_l, &cur_r, &ref_l, &ref_r, sr, &config)?;

    let idx_100 = band_index_for_freq(100.0);
    let idx_4k = band_index_for_freq(4000.0);
    let delta_curve = compute_spectrum_delta(
        &analysis.current_spectrum,
        &analysis.reference_spectrum,
        config.max_boost_cut_db,
        config.smoothing_passes,
    );

    let err_100_raw = (delta_curve.raw_delta_db[idx_100] - 4.0).abs();
    let err_4k_raw = (delta_curve.raw_delta_db[idx_4k] - (-3.5)).abs();
    assert!(
        err_100_raw <= 0.25,
        "100 Hz raw delta error too high: {} (measured {})",
        err_100_raw,
        delta_curve.raw_delta_db[idx_100]
    );
    assert!(
        err_4k_raw <= 0.25,
        "4 kHz raw delta error too high: {} (measured {})",
        err_4k_raw,
        delta_curve.raw_delta_db[idx_4k]
    );
    assert!(
        (analysis.smoothed_delta_db[idx_100] - 4.0).abs() <= 0.50,
        "100 Hz smoothed delta error too high: {}",
        analysis.smoothed_delta_db[idx_100]
    );
    assert!(
        (analysis.smoothed_delta_db[idx_4k] - (-3.5)).abs() <= 0.50,
        "4 kHz smoothed delta error too high: {}",
        analysis.smoothed_delta_db[idx_4k]
    );

    assert!(
        analysis.fit_rmse_db <= 0.75,
        "fit_rmse_db exceeded 0.75 dB: {}",
        analysis.fit_rmse_db
    );

    let solved_curve = compute_eq_curve_db(&analysis.solved_eq, sr);
    for (idx, &v) in solved_curve.iter().enumerate() {
        assert!(v.is_finite(), "non-finite solved curve at band {idx}");
    }

    let mut proc = MatchEqProcessor::new(sr);
    proc.set_solution(&analysis.solved_eq, 1.0, 0.0);
    proc.snap_to_targets();
    let mut matched_l = cur_l.clone();
    let mut matched_r = cur_r.clone();
    proc.process_offline(&mut matched_l, &mut matched_r);

    let analyzer = ThirdOctaveAnalyzer::new(sr, config.gate_threshold_dbfs)?;
    let matched_spec = analyzer.analyze_stereo(&matched_l, &matched_r)?;

    let before_delta = compute_spectrum_delta(
        &analysis.current_spectrum,
        &analysis.reference_spectrum,
        config.max_boost_cut_db,
        0,
    );
    let after_delta = compute_spectrum_delta(
        &matched_spec,
        &analysis.reference_spectrum,
        config.max_boost_cut_db,
        0,
    );

    let mse_before: f64 = before_delta.raw_delta_db.iter().map(|d| d * d).sum::<f64>()
        / (THIRD_OCTAVE_BAND_COUNT as f64);
    let mse_after: f64 = after_delta.raw_delta_db.iter().map(|d| d * d).sum::<f64>()
        / (THIRD_OCTAVE_BAND_COUNT as f64);
    let reduction = 1.0 - (mse_after / mse_before.max(1e-12));
    assert!(
        reduction >= 0.65,
        "expected >= 65% MSE reduction, got {:.2}% (before={:.4}, after={:.4})",
        reduction * 100.0,
        mse_before,
        mse_after
    );
    Ok(())
}

#[test]
fn stereo_field_and_dynamics_accuracy() -> Result<(), MatchDspError> {
    let sr = 48_000_u32;
    let frames = (sr as usize) * 4;
    let mut mono = Vec::with_capacity(frames);
    let mut inv = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / f64::from(sr);
        let s = 0.4 * (2.0 * PI * 440.0 * t).sin() + 0.2 * (2.0 * PI * 1500.0 * t).sin();
        mono.push(s);
        inv.push(-s);
    }

    let config = ReferenceMatchConfig::default();
    let analysis_mono_vs_inv = analyze_reference_match(&mono, &mono, &mono, &inv, sr, &config)?;

    assert!(
        analysis_mono_vs_inv.stereo.full_width_current.abs() <= 1e-4,
        "mono width should be 0.0, got {}",
        analysis_mono_vs_inv.stereo.full_width_current
    );
    assert!(
        (analysis_mono_vs_inv.stereo.full_correlation_current - 1.0).abs() <= 1e-4,
        "mono correlation should be +1.0, got {}",
        analysis_mono_vs_inv.stereo.full_correlation_current
    );
    assert!(
        (analysis_mono_vs_inv.stereo.full_width_reference - 1.0).abs() <= 1e-4,
        "inverted width should be 1.0, got {}",
        analysis_mono_vs_inv.stereo.full_width_reference
    );
    assert!(
        (analysis_mono_vs_inv.stereo.full_correlation_reference - (-1.0)).abs() <= 1e-4,
        "inverted correlation should be -1.0, got {}",
        analysis_mono_vs_inv.stereo.full_correlation_reference
    );

    let (wide_l, wide_r) = generate_white_noise_stereo(frames, 2026, 0.3);
    let analysis_wide_a = analyze_reference_match(&wide_l, &wide_r, &mono, &mono, sr, &config)?;
    let analysis_wide_b = analyze_reference_match(&wide_l, &wide_r, &mono, &mono, sr, &config)?;

    assert!(
        (analysis_wide_a.stereo.full_width_current - 0.5).abs() <= 0.03,
        "uncorrelated noise width should be ~0.5, got {}",
        analysis_wide_a.stereo.full_width_current
    );
    assert_eq!(analysis_wide_a.dynamics, analysis_wide_b.dynamics);
    assert!(analysis_wide_a.dynamics.current_plr_db.is_finite());
    assert!(analysis_wide_a.dynamics.current_lra_lu >= 0.0);
    assert!(analysis_wide_a.dynamics.current_crest_db > 0.0);
    Ok(())
}

#[test]
fn rt_process_block_zero_alloc_under_assert_no_alloc() {
    let sr = 48_000_u32;
    let mut proc = MatchEqProcessor::new(sr);
    let bands = sample_eq_solution();
    proc.set_solution(&bands, 0.75, -0.5);

    let mut left = [0.0_f64; BLOCK_FRAMES];
    let mut right = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let phase = 2.0 * PI * 330.0 * (i as f64) / f64::from(sr);
        left[i] = 0.25 * phase.sin();
        right[i] = 0.25 * phase.cos();
    }

    assert_no_alloc(|| {
        for block_idx in 0..512_usize {
            if block_idx % 64 == 0 {
                let amount = if (block_idx / 64) % 2 == 0 { 1.0 } else { 0.4 };
                proc.set_solution(&bands, amount, -0.25);
            }
            if block_idx == 256 {
                proc.set_bypass(true);
            } else if block_idx == 320 {
                proc.set_bypass(false);
            }
            proc.process_block(&mut left, &mut right);
        }
    });

    for i in 0..BLOCK_FRAMES {
        assert!(left[i].is_finite() && right[i].is_finite());
    }
}

#[test]
fn rt_block_vs_offline_determinism_within_1e_6_and_numeric_safety() {
    let sr = 48_000_u32;
    let total_frames = BLOCK_FRAMES * 40;
    let (src_l, src_r) = generate_white_noise_stereo(total_frames, 777, 0.35);
    let bands = sample_eq_solution();

    let mut rt_proc = MatchEqProcessor::new(sr);
    rt_proc.set_solution(&bands, 0.85, -0.4);
    let mut rt_l = src_l.clone();
    let mut rt_r = src_r.clone();
    for start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (start + BLOCK_FRAMES).min(total_frames);
        rt_proc.process_block(&mut rt_l[start..end], &mut rt_r[start..end]);
    }

    let mut offline_proc = MatchEqProcessor::new(sr);
    offline_proc.set_solution(&bands, 0.85, -0.4);
    let mut off_l = src_l;
    let mut off_r = src_r;
    offline_proc.process_offline(&mut off_l, &mut off_r);

    let mut max_err = 0.0_f64;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(off_l[i].is_finite() && off_r[i].is_finite());
        max_err = max_err
            .max((rt_l[i] - off_l[i]).abs())
            .max((rt_r[i] - off_r[i]).abs());
    }
    assert!(
        max_err <= 1e-6,
        "RT vs offline max error exceeded 1e-6: {max_err}"
    );

    let mut poison_l = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-310];
    let mut poison_r = [1e-310, f64::NAN, 0.1, -0.1];
    rt_proc.reset();
    rt_proc.process_block(&mut poison_l, &mut poison_r);
    for i in 0..poison_l.len() {
        assert!(poison_l[i].is_finite() && poison_r[i].is_finite());
        assert!(!poison_l[i].is_subnormal() && !poison_r[i].is_subnormal());
    }
}

#[test]
fn invalid_inputs_return_explicit_errors() {
    let config = ReferenceMatchConfig::default();
    let empty: [f64; 0] = [];
    let silence = vec![0.0_f64; 8192];
    let short = vec![0.1_f64; 64];

    assert_eq!(
        analyze_reference_match(&short, &short, &short, &short, 0, &config),
        Err(MatchDspError::InvalidSampleRate(0))
    );
    assert_eq!(
        analyze_reference_match(&empty, &empty, &short, &short, 48_000, &config),
        Err(MatchDspError::EmptyAudioBuffer)
    );
    assert_eq!(
        analyze_reference_match(&short, &silence, &short, &short, 48_000, &config),
        Err(MatchDspError::ChannelLengthMismatch {
            left: short.len(),
            right: silence.len(),
        })
    );
    assert_eq!(
        analyze_reference_match(&silence, &silence, &silence, &silence, 48_000, &config),
        Err(MatchDspError::SignalBelowGateThreshold)
    );
}

fn sample_eq_solution() -> [MatchEqBandSpec; MATCH_EQ_BAND_COUNT] {
    [
        MatchEqBandSpec {
            kind: MatchEqFilterKind::LowShelf,
            freq_hz: 80.0,
            gain_db: 2.5,
            q: 0.707,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 160.0,
            gain_db: -1.8,
            q: 1.4,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 400.0,
            gain_db: 1.2,
            q: 2.0,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 1000.0,
            gain_db: -1.0,
            q: 1.5,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 2500.0,
            gain_db: 2.0,
            q: 1.8,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 5000.0,
            gain_db: -2.5,
            q: 1.6,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 8000.0,
            gain_db: 1.5,
            q: 1.2,
        },
        MatchEqBandSpec {
            kind: MatchEqFilterKind::HighShelf,
            freq_hz: 12000.0,
            gain_db: 1.8,
            q: 0.707,
        },
    ]
}
