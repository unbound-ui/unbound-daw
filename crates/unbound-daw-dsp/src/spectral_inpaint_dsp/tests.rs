use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;

use super::engine::{
    InpaintFftSize, InpaintMode, InpaintOutputMode, InpaintOverlapFactor, InpaintWindowKind,
    SpectralInpaintConfig, SpectralInpaintEngine,
};
use super::harmonic_tracker::{HarmonicCombTracker, HarmonicFilterMode};
use crate::BLOCK_FRAMES;

fn peak_abs(samples: &[f32]) -> f32 {
    let mut m = 0.0_f32;
    for &s in samples {
        let a = s.abs();
        if a > m {
            m = a;
        }
    }
    m
}

fn rms_abs(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &s in samples {
        let v = s as f64;
        sum += v * v;
    }
    (sum / (samples.len() as f64)).sqrt()
}

fn tone_db_at_freq(samples: &[f32], sample_rate_hz: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return -120.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let omega = 2.0 * PI * target_hz / sample_rate_hz;
    for (i, &s) in samples.iter().enumerate() {
        let ang = omega * (i as f64);
        re += (s as f64) * ang.cos();
        im -= (s as f64) * ang.sin();
    }
    let mag = (re * re + im * im).sqrt() * 2.0 / (n as f64);
    20.0 * mag.max(1e-9).log10()
}

#[test]
fn source_hygiene_guard() {
    let all_files = [
        ("mod.rs", include_str!("mod.rs"), false),
        ("fft.rs", include_str!("fft.rs"), false),
        ("inpaint_ops.rs", include_str!("inpaint_ops.rs"), false),
        (
            "harmonic_tracker.rs",
            include_str!("harmonic_tracker.rs"),
            false,
        ),
        ("engine.rs", include_str!("engine.rs"), false),
        ("tests.rs", include_str!("tests.rs"), true),
    ];

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_tok = concat!(".un", "wrap(");
    let expect_tok = concat!(".ex", "pect(");
    let panic_tok = concat!("pa", "nic!(");
    let todo_tok = concat!("to", "do!(");
    let unimpl_tok = concat!("unimp", "lemented!(");

    for (name, src, is_test) in all_files {
        assert!(!src.contains(line_comment), "line comment in {name}");
        assert!(!src.contains(block_comment), "block comment in {name}");
        assert!(!src.contains(unsafe_kw), "forbidden kw1 in {name}");
        assert!(!src.contains(extern_kw), "forbidden kw2 in {name}");
        assert!(!src.contains(hash_map), "forbidden map1 in {name}");
        assert!(!src.contains(hash_set), "forbidden map2 in {name}");
        if !is_test {
            assert!(!src.contains(unwrap_tok), "forbidden call1 in {name}");
            assert!(!src.contains(expect_tok), "forbidden call2 in {name}");
            assert!(!src.contains(panic_tok), "forbidden macro1 in {name}");
            assert!(!src.contains(todo_tok), "forbidden macro2 in {name}");
            assert!(!src.contains(unimpl_tok), "forbidden macro3 in {name}");
        }
    }
}

#[test]
fn cola_bypass_perfect_reconstruction_all_geometries() {
    let fft_sizes = [
        InpaintFftSize::Size512,
        InpaintFftSize::Size1024,
        InpaintFftSize::Size2048,
        InpaintFftSize::Size4096,
    ];
    let windows = [
        InpaintWindowKind::RootHann,
        InpaintWindowKind::BlackmanHarris4,
    ];
    let overlaps = [InpaintOverlapFactor::X4, InpaintOverlapFactor::X8];
    let sr = 48_000.0;

    for &fft_size in &fft_sizes {
        for &window_kind in &windows {
            for &overlap in &overlaps {
                let cfg = SpectralInpaintConfig {
                    sample_rate_hz: sr,
                    fft_size,
                    window_kind,
                    overlap,
                    mode: InpaintMode::ReplaceInterpolate,
                    output_mode: InpaintOutputMode::Processed,
                    wet_mix: 1.0,
                    ..SpectralInpaintConfig::default()
                };
                let mut engine = SpectralInpaintEngine::new(cfg).unwrap();
                let latency = engine.latency_samples();
                let total = latency * 4;
                let mut in_l = vec![0.0_f32; total];
                let mut in_r = vec![0.0_f32; total];
                for i in 0..total {
                    let t = (i as f64) / sr;
                    let s = (0.4 * (2.0 * PI * 440.0 * t).sin()
                        + 0.25 * (2.0 * PI * 1320.0 * t).sin()) as f32;
                    in_l[i] = s;
                    in_r[i] = -s * 0.8;
                }
                let mut out_l = vec![0.0_f32; total];
                let mut out_r = vec![0.0_f32; total];
                engine
                    .process_offline_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
                    .unwrap();

                let mut max_err = 0.0_f32;
                for i in (latency * 2)..total {
                    let err_l = (out_l[i] - in_l[i - latency]).abs();
                    let err_r = (out_r[i] - in_r[i - latency]).abs();
                    max_err = max_err.max(err_l).max(err_r);
                }
                assert!(
                    max_err <= 1e-6,
                    "COLA failed for {:?} {:?} {:?}: max_err={max_err}",
                    fft_size,
                    window_kind,
                    overlap
                );
            }
        }
    }
}

#[test]
fn narrowband_3000hz_interference_removal() {
    let sr = 48_000.0;
    let fft_size = InpaintFftSize::Size2048;
    let cfg = SpectralInpaintConfig {
        sample_rate_hz: sr,
        fft_size,
        window_kind: InpaintWindowKind::BlackmanHarris4,
        overlap: InpaintOverlapFactor::X4,
        mode: InpaintMode::ReplaceInterpolate,
        output_mode: InpaintOutputMode::Processed,
        attenuation_db: -48.0,
        time_freq_balance: 0.0,
        transient_protect: 0.0,
        griffin_lim_iters: 0,
        wet_mix: 1.0,
    };
    let mut engine = SpectralInpaintEngine::new(cfg).unwrap();
    let bins = fft_size.num_bins();
    let bin_hz = sr / (fft_size.as_usize() as f64);
    let mut mask = vec![0.0_f32; bins];
    for (k, w) in mask.iter_mut().enumerate() {
        let freq = (k as f64) * bin_hz;
        if (freq - 3000.0).abs() <= 140.0 {
            *w = 1.0;
        }
    }
    engine.set_active_bin_mask(&mask);

    let total = 16_384_usize;
    let mut in_l = vec![0.0_f32; total];
    let mut in_r = vec![0.0_f32; total];
    for i in 0..total {
        let t = (i as f64) / sr;
        let clean = 0.5 * (2.0 * PI * 440.0 * t).sin();
        let interferer = 0.4 * (2.0 * PI * 3000.0 * t).sin();
        in_l[i] = (clean + interferer) as f32;
        in_r[i] = (clean + interferer) as f32;
    }

    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    engine
        .process_offline_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
        .unwrap();

    let latency = engine.latency_samples();
    let tail_in = &in_l[(latency * 2)..(total - latency)];
    let tail_out = &out_l[(latency * 3)..total];
    let in_3k = tone_db_at_freq(tail_in, sr, 3000.0);
    let out_3k = tone_db_at_freq(tail_out, sr, 3000.0);
    let attenuation = in_3k - out_3k;
    assert!(
        attenuation >= 24.0,
        "expected >= 24 dB 3000Hz attenuation, got {attenuation:.2} dB"
    );

    let in_440 = tone_db_at_freq(tail_in, sr, 440.0);
    let out_440 = tone_db_at_freq(tail_out, sr, 440.0);
    assert!(
        (in_440 - out_440).abs() <= 0.5,
        "passband 440Hz shifted too much: in={in_440:.2} out={out_440:.2}"
    );
}

#[test]
fn transient_protection_preserves_impulse_energy() {
    let sr = 48_000.0;
    let fft_size = InpaintFftSize::Size1024;
    let total = 8192_usize;
    let mut input = vec![0.0_f32; total];
    input[4096] = 0.95;

    let mask = vec![1.0_f32; fft_size.num_bins()];

    let cfg_off = SpectralInpaintConfig {
        sample_rate_hz: sr,
        fft_size,
        window_kind: InpaintWindowKind::RootHann,
        overlap: InpaintOverlapFactor::X4,
        mode: InpaintMode::Attenuate,
        output_mode: InpaintOutputMode::Processed,
        attenuation_db: -36.0,
        time_freq_balance: 0.0,
        transient_protect: 0.0,
        griffin_lim_iters: 0,
        wet_mix: 1.0,
    };
    let mut engine_off = SpectralInpaintEngine::new(cfg_off).unwrap();
    engine_off.set_active_bin_mask(&mask);
    let mut out_off_l = vec![0.0_f32; total];
    let mut out_off_r = vec![0.0_f32; total];
    engine_off
        .process_offline_stereo(&input, &input, &mut out_off_l, &mut out_off_r)
        .unwrap();

    let cfg_on = SpectralInpaintConfig {
        sample_rate_hz: sr,
        fft_size,
        window_kind: InpaintWindowKind::RootHann,
        overlap: InpaintOverlapFactor::X4,
        mode: InpaintMode::Attenuate,
        output_mode: InpaintOutputMode::Processed,
        attenuation_db: -36.0,
        time_freq_balance: 0.0,
        transient_protect: 0.9,
        griffin_lim_iters: 0,
        wet_mix: 1.0,
    };
    let mut engine_on = SpectralInpaintEngine::new(cfg_on).unwrap();
    engine_on.set_active_bin_mask(&mask);
    let mut out_on_l = vec![0.0_f32; total];
    let mut out_on_r = vec![0.0_f32; total];
    engine_on
        .process_offline_stereo(&input, &input, &mut out_on_l, &mut out_on_r)
        .unwrap();

    let peak_off = peak_abs(&out_off_l);
    let peak_on = peak_abs(&out_on_l);
    assert!(
        peak_on > peak_off * 3.0,
        "transient protect should preserve peak: on={peak_on:.4} off={peak_off:.4}"
    );
}

#[test]
fn dry_wet_and_residual_diff_identity() {
    let sr = 48_000.0;
    let fft_size = InpaintFftSize::Size1024;
    let total = 6144_usize;
    let mut in_l = vec![0.0_f32; total];
    let mut in_r = vec![0.0_f32; total];
    for i in 0..total {
        let t = (i as f64) / sr;
        let s = (0.4 * (2.0 * PI * 440.0 * t).sin() + 0.35 * (2.0 * PI * 2500.0 * t).sin()) as f32;
        in_l[i] = s;
        in_r[i] = s * 0.9;
    }

    let bins = fft_size.num_bins();
    let bin_hz = sr / (fft_size.as_usize() as f64);
    let mut mask = vec![0.0_f32; bins];
    for (k, w) in mask.iter_mut().enumerate() {
        if ((k as f64) * bin_hz - 2500.0).abs() <= 150.0 {
            *w = 1.0;
        }
    }

    let run_mode = |mode: InpaintOutputMode| -> Vec<f32> {
        let cfg = SpectralInpaintConfig {
            sample_rate_hz: sr,
            fft_size,
            window_kind: InpaintWindowKind::RootHann,
            overlap: InpaintOverlapFactor::X4,
            mode: InpaintMode::ReplaceInterpolate,
            output_mode: mode,
            attenuation_db: -36.0,
            time_freq_balance: 0.0,
            transient_protect: 0.0,
            griffin_lim_iters: 0,
            wet_mix: 1.0,
        };
        let mut engine = SpectralInpaintEngine::new(cfg).unwrap();
        engine.set_active_bin_mask(&mask);
        let mut out_l = vec![0.0_f32; total];
        let mut out_r = vec![0.0_f32; total];
        engine
            .process_offline_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
            .unwrap();
        out_l
    };

    let wet = run_mode(InpaintOutputMode::Processed);
    let dry = run_mode(InpaintOutputMode::Dry);
    let residual = run_mode(InpaintOutputMode::ResidualDiff);

    let mut max_err = 0.0_f32;
    for i in 0..total {
        let diff = (dry[i] - wet[i]) - residual[i];
        max_err = max_err.max(diff.abs());
    }
    assert!(
        max_err <= 1e-5,
        "residual identity failed: max_err={max_err}"
    );
    assert!(rms_abs(&residual) > 0.01);
}

#[test]
fn harmonic_comb_tracker_follows_pitch_and_masks_partials() {
    let sr = 48_000.0;
    let fft_size = 4096_usize;
    let bins = fft_size / 2 + 1;
    let bin_hz = sr / (fft_size as f64);

    let build_mag = |f0: f64| -> Vec<f64> {
        let mut mag = vec![1e-5_f64; bins];
        for p in 1..=8_usize {
            let center = f0 * (p as f64) / bin_hz;
            let amp = 1.0 / (p as f64);
            let lo = (center - 3.0).floor().max(0.0) as usize;
            let hi = (center + 3.0).ceil().min((bins - 1) as f64) as usize;
            for (k, slot) in mag.iter_mut().enumerate().take(hi + 1).skip(lo) {
                let d = (k as f64) - center;
                *slot += amp * (-0.5 * d * d).exp();
            }
        }
        mag
    };

    let mut tracker = HarmonicCombTracker::new(sr, fft_size, 220.0)
        .with_cent_tolerance(250.0)
        .with_filter_mode(HarmonicFilterMode::All)
        .with_max_partials(16)
        .with_feather_bins(2.0);

    let mag_220 = build_mag(220.0);
    let est_220 = tracker.track_frame(&mag_220);
    let cents_220 = (1200.0 * (est_220 / 220.0).log2()).abs();
    assert!(cents_220 <= 15.0, "220Hz error={cents_220:.2} cents");

    let mag_240 = build_mag(240.0);
    let est_240 = tracker.track_frame(&mag_240);
    let cents_240 = (1200.0 * (est_240 / 240.0).log2()).abs();
    assert!(cents_240 <= 15.0, "240Hz error={cents_240:.2} cents");

    let mut mask = vec![0.0_f32; bins];
    tracker.generate_comb_mask(&mut mask);
    let h1_bin = (240.0 / bin_hz).round() as usize;
    let h3_bin = (720.0 / bin_hz).round() as usize;
    assert!(mask[h1_bin] > 0.8);
    assert!(mask[h3_bin] > 0.8);

    let odd_tracker = tracker
        .clone()
        .with_filter_mode(HarmonicFilterMode::OddOnly);
    let mut odd_mask = vec![0.0_f32; bins];
    odd_tracker.generate_comb_mask(&mut odd_mask);
    let h2_bin = (480.0 / bin_hz).round() as usize;
    assert!(odd_mask[h1_bin] > 0.8);
    assert!(odd_mask[h2_bin] < 1e-4);
}

#[test]
fn rt_process_block_zero_heap_alloc() {
    let cfg = SpectralInpaintConfig::default();
    let mut engine = SpectralInpaintEngine::new(cfg).unwrap();
    let mut mask = vec![0.0_f32; InpaintFftSize::Size2048.num_bins()];
    mask[100] = 1.0;
    mask[101] = 0.8;
    engine.set_active_bin_mask(&mask);

    let mut left = [0.25_f32; BLOCK_FRAMES];
    let mut right = [-0.25_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        let mut block = 0_usize;
        while block < 256 {
            let _ = engine.process_block(&mut left, &mut right);
            block += 1;
        }
    });
}

#[test]
fn rt_chunked_vs_offline_parity() {
    let sr = 48_000.0;
    let fft_size = InpaintFftSize::Size1024;
    let total = 4096_usize;
    let mut in_l = vec![0.0_f32; total];
    let mut in_r = vec![0.0_f32; total];
    for i in 0..total {
        let t = (i as f64) / sr;
        in_l[i] = (0.3 * (2.0 * PI * 330.0 * t).sin() + 0.2 * (2.0 * PI * 1800.0 * t).sin()) as f32;
        in_r[i] = (0.25 * (2.0 * PI * 550.0 * t).sin()) as f32;
    }

    let cfg = SpectralInpaintConfig {
        sample_rate_hz: sr,
        fft_size,
        window_kind: InpaintWindowKind::BlackmanHarris4,
        overlap: InpaintOverlapFactor::X4,
        mode: InpaintMode::ReplaceInterpolate,
        output_mode: InpaintOutputMode::Processed,
        attenuation_db: -30.0,
        time_freq_balance: 0.4,
        transient_protect: 0.3,
        griffin_lim_iters: 0,
        wet_mix: 0.85,
    };
    let mut mask = vec![0.0_f32; fft_size.num_bins()];
    for slot in mask.iter_mut().take(48).skip(32) {
        *slot = 1.0;
    }

    let mut offline_engine = SpectralInpaintEngine::new(cfg.clone()).unwrap();
    offline_engine.set_active_bin_mask(&mask);
    let mut ref_l = vec![0.0_f32; total];
    let mut ref_r = vec![0.0_f32; total];
    offline_engine
        .process_offline_stereo(&in_l, &in_r, &mut ref_l, &mut ref_r)
        .unwrap();

    for &chunk_size in &[32_usize, 64, 128, 256] {
        let mut rt_engine = SpectralInpaintEngine::new(cfg.clone()).unwrap();
        rt_engine.set_active_bin_mask(&mask);
        let mut rt_l = in_l.clone();
        let mut rt_r = in_r.clone();
        let mut offset = 0_usize;
        while offset < total {
            let end = (offset + chunk_size).min(total);
            rt_engine
                .process_block(&mut rt_l[offset..end], &mut rt_r[offset..end])
                .unwrap();
            offset = end;
        }
        let mut max_err = 0.0_f32;
        for i in 0..total {
            max_err = max_err
                .max((rt_l[i] - ref_l[i]).abs())
                .max((rt_r[i] - ref_r[i]).abs());
        }
        assert!(
            max_err <= 1e-6,
            "chunk size {chunk_size} parity failed: max_err={max_err}"
        );
    }
}

#[test]
fn nan_inf_denormal_immunity() {
    let cfg = SpectralInpaintConfig {
        fft_size: InpaintFftSize::Size512,
        ..SpectralInpaintConfig::default()
    };
    let mut engine = SpectralInpaintEngine::new(cfg).unwrap();
    let mut left = vec![0.0_f32; 1024];
    let mut right = vec![0.0_f32; 1024];
    left[0] = f32::NAN;
    left[1] = f32::INFINITY;
    left[2] = f32::NEG_INFINITY;
    left[3] = 1e-42_f32;
    right[0] = -f32::NAN;
    right[4] = 1e-40_f32;

    engine.process_block(&mut left, &mut right).unwrap();
    for &s in left.iter().chain(right.iter()) {
        assert!(s.is_finite(), "non-finite output detected: {s}");
    }
}
