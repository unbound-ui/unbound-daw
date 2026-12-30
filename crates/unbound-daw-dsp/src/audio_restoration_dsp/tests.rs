use crate::audio_restoration_dsp::{
    AudioRestorationRack, DeClickConfig, DeClickProcessor, DeClipConfig, DeClipProcessor,
    DeHumConfig, DeHumProcessor, SpectralDeNoiseConfig, SpectralDeNoiseProcessor,
};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};
use assert_no_alloc::assert_no_alloc;
use std::f64::consts::PI;

fn rms_f64(data: &[f64]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let acc: f64 = data.iter().map(|v| v * v).sum();
    (acc / data.len() as f64).sqrt()
}

fn snr_db(clean: &[f64], test: &[f64]) -> f64 {
    let n = clean.len().min(test.len());
    let sig_pow: f64 = clean[..n].iter().map(|v| v * v).sum();
    let err_pow: f64 = clean[..n]
        .iter()
        .zip(test[..n].iter())
        .map(|(a, b)| (a - b) * (a - b))
        .sum();
    if err_pow <= 1.0e-18 {
        return 120.0;
    }
    10.0 * (sig_pow / err_pow).log10()
}

fn goertzel_amp(data: &[f64], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut s1 = 0.0_f64;
    let mut s2 = 0.0_f64;
    for &x in data {
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    2.0 * power.max(0.0).sqrt() / (data.len().max(1) as f64)
}

#[test]
fn source_hygiene_guard() {
    let sources: [(&str, &str, bool); 8] = [
        ("mod.rs", include_str!("mod.rs"), false),
        ("config.rs", include_str!("config.rs"), false),
        ("de_click.rs", include_str!("de_click.rs"), false),
        ("de_clip.rs", include_str!("de_clip.rs"), false),
        ("de_hum.rs", include_str!("de_hum.rs"), false),
        (
            "spectral_denoise.rs",
            include_str!("spectral_denoise.rs"),
            false,
        ),
        ("rack.rs", include_str!("rack.rs"), false),
        ("tests.rs", include_str!("tests.rs"), true),
    ];

    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe "),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimp", "lemented!("),
    ];

    for (name, src, is_test) in sources {
        for pat in global_forbidden {
            assert!(
                !src.contains(pat),
                "forbidden token '{}' found in {}",
                pat,
                name
            );
        }
        if !is_test {
            for pat in prod_forbidden {
                assert!(
                    !src.contains(pat),
                    "forbidden prod token '{}' found in {}",
                    pat,
                    name
                );
            }
        }
    }
}

#[test]
fn de_click_repairs_impulses_and_preserves_clean() {
    let sr = 48_000.0;
    let total = 4096;
    let mut clean = vec![0.0_f64; total];
    for (n, slot) in clean.iter_mut().enumerate() {
        let t = n as f64 / sr;
        *slot = 0.25 * (2.0 * PI * 440.0 * t).sin() + 0.15 * (2.0 * PI * 880.0 * t).sin();
    }

    let mut clean_proc = DeClickProcessor::new(DeClickConfig::default()).unwrap();
    let delay = clean_proc.latency_frames();
    let mut clean_out = clean.clone();
    clean_proc.process_slice(&mut clean_out);
    assert_eq!(clean_proc.clicks_detected(), 0);
    let mut max_diff = 0.0_f64;
    for n in delay..total {
        let diff = (clean_out[n] - clean[n - delay]).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert_eq!(max_diff, 0.0);

    let mut clicked = clean.clone();
    for k in 0..12 {
        let idx = 300 + k * 280;
        let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
        clicked[idx] += sign * 0.9;
    }

    let mut proc = DeClickProcessor::new(DeClickConfig::default()).unwrap();
    let mut repaired = clicked.clone();
    proc.process_slice(&mut repaired);
    assert!(proc.clicks_detected() >= 10);

    let err_before = rms_f64(
        &clean[..total - delay]
            .iter()
            .zip(clicked[..total - delay].iter())
            .map(|(a, b)| a - b)
            .collect::<Vec<f64>>(),
    );
    let err_after = rms_f64(
        &clean[..total - delay]
            .iter()
            .zip(repaired[delay..total].iter())
            .map(|(a, b)| a - b)
            .collect::<Vec<f64>>(),
    );
    let reduction_db = 20.0 * (err_before / err_after.max(1.0e-12)).log10();
    assert!(
        reduction_db >= 20.0,
        "click reduction was {} dB",
        reduction_db
    );
}

#[test]
fn de_clip_reconstructs_plateaus_and_preserves_unclipped() {
    let sr = 48_000.0;
    let total = 4096;
    let mut clean = vec![0.0_f64; total];
    for (n, slot) in clean.iter_mut().enumerate() {
        let t = n as f64 / sr;
        *slot = 0.5 * (2.0 * PI * 320.0 * t).sin();
    }

    let cfg = DeClipConfig {
        enabled: true,
        auto_threshold: false,
        threshold_linear: 0.7,
        flat_slope_epsilon: 1.0e-3,
        min_run_length: 2,
        max_run_length: 128,
        makeup_headroom_db: 0.0,
    };

    let mut clean_proc = DeClipProcessor::new(cfg.clone()).unwrap();
    let delay = clean_proc.latency_frames();
    let mut clean_out = clean.clone();
    clean_proc.process_slice(&mut clean_out);
    assert_eq!(clean_proc.clip_runs_detected(), 0);
    let mut max_diff = 0.0_f64;
    for n in delay..total {
        let diff = (clean_out[n] - clean[n - delay]).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert_eq!(max_diff, 0.0);

    let mut orig = vec![0.0_f64; total];
    let mut clipped = vec![0.0_f64; total];
    for n in 0..total {
        let t = n as f64 / sr;
        let v = 1.0 * (2.0 * PI * 300.0 * t).sin() + 0.35 * (2.0 * PI * 750.0 * t).sin();
        orig[n] = v;
        clipped[n] = v.clamp(-0.7, 0.7);
    }

    let mut proc = DeClipProcessor::new(cfg).unwrap();
    let mut repaired = clipped.clone();
    proc.process_slice(&mut repaired);
    assert!(proc.clip_runs_detected() > 0);

    let snr_in = snr_db(&orig[..total - delay], &clipped[..total - delay]);
    let snr_out = snr_db(&orig[..total - delay], &repaired[delay..total]);
    let gain_db = snr_out - snr_in;
    assert!(gain_db >= 10.0, "de-clip SNR gain was {} dB", gain_db);
}

#[test]
fn de_hum_suppresses_harmonics_without_coloring_440hz() {
    let sr = 48_000.0;
    let total = 96_000;
    let mut signal = vec![0.0_f64; total];
    for (n, slot) in signal.iter_mut().enumerate() {
        let t = n as f64 / sr;
        let tone = 0.5 * (2.0 * PI * 440.0 * t).sin();
        let hum = 0.25 * (2.0 * PI * 50.0 * t).sin()
            + 0.15 * (2.0 * PI * 100.0 * t).sin()
            + 0.10 * (2.0 * PI * 150.0 * t).sin()
            + 0.05 * (2.0 * PI * 200.0 * t).sin()
            + 0.03 * (2.0 * PI * 250.0 * t).sin()
            + 0.02 * (2.0 * PI * 450.0 * t).sin();
        *slot = tone + hum;
    }

    let cfg = DeHumConfig {
        enabled: true,
        fundamental_hz: 50.0,
        num_harmonics: 9,
        q_factor: 35.0,
        adaptive_tracking: false,
        max_drift_hz: 2.5,
        tracking_alpha: 0.05,
    };
    let mut proc = DeHumProcessor::new(sr, cfg).unwrap();
    let mut out = signal.clone();
    proc.process_slice(&mut out);

    let settle = 72_000;
    let in_slice = &signal[settle..];
    let out_slice = &out[settle..];

    let amp_440_in = goertzel_amp(in_slice, 440.0, sr);
    let amp_440_out = goertzel_amp(out_slice, 440.0, sr);
    let ripple_db = (20.0 * (amp_440_out / amp_440_in.max(1.0e-12)).log10()).abs();
    assert!(ripple_db < 0.25, "440 Hz ripple was {} dB", ripple_db);

    let amp_50_in = goertzel_amp(in_slice, 50.0, sr);
    let amp_50_out = goertzel_amp(out_slice, 50.0, sr);
    let atten_50_db = 20.0 * (amp_50_in / amp_50_out.max(1.0e-12)).log10();
    assert!(
        atten_50_db >= 30.0,
        "50 Hz attenuation was {} dB",
        atten_50_db
    );
}

#[test]
fn spectral_denoise_improves_snr_by_at_least_12db() {
    let sr = 48_000.0;
    let noise_len = 8192;
    let sig_len = 16_384;
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5EED_0552));

    let noise_amp = 0.12_f64;
    let mut noise_only = vec![0.0_f64; noise_len];
    for slot in &mut noise_only {
        *slot = (((rng.next_u64() >> 11) as f64 / ((1_u64 << 53) as f64)) * 2.0 - 1.0) * noise_amp;
    }

    let learn_cfg = SpectralDeNoiseConfig {
        enabled: true,
        learn_mode: true,
        reduction_db: 30.0,
        over_subtraction: 1.5,
        smoothing_alpha: 0.98,
        floor_gain: 0.01,
    };
    let mut proc = SpectralDeNoiseProcessor::new(sr, learn_cfg).unwrap();
    let mut learn_buf = noise_only.clone();
    proc.process_slice(&mut learn_buf);
    let fp = proc.export_fingerprint();
    assert!(fp.frame_count > 10);

    let apply_cfg = SpectralDeNoiseConfig {
        enabled: true,
        learn_mode: false,
        reduction_db: 30.0,
        over_subtraction: 1.5,
        smoothing_alpha: 0.98,
        floor_gain: 0.01,
    };
    proc.set_config(apply_cfg).unwrap();
    proc.reset();
    proc.load_fingerprint(&fp).unwrap();

    let noise_rms = noise_amp / 3.0_f64.sqrt();
    let target_sig_rms = noise_rms * 10.0_f64.powf(5.0 / 20.0);
    let sig_amp = target_sig_rms * 2.0_f64.sqrt();

    let mut clean = vec![0.0_f64; sig_len];
    let mut noisy = vec![0.0_f64; sig_len];
    for n in 0..sig_len {
        let t = n as f64 / sr;
        let s = sig_amp * (2.0 * PI * 1000.0 * t).sin();
        let w = (((rng.next_u64() >> 11) as f64 / ((1_u64 << 53) as f64)) * 2.0 - 1.0) * noise_amp;
        clean[n] = s;
        noisy[n] = s + w;
    }

    let mut out = noisy.clone();
    proc.process_slice(&mut out);

    let delay = proc.latency_frames();
    let start = 4096;
    let end = sig_len - delay;
    let snr_in = snr_db(&clean[start..end], &noisy[start..end]);
    let snr_out = snr_db(&clean[start..end], &out[start + delay..end + delay]);
    let improvement = snr_out - snr_in;
    assert!(
        improvement >= 12.0,
        "denoise SNR improvement was {} dB (in={}, out={})",
        improvement,
        snr_in,
        snr_out
    );
}

#[test]
fn rt_zero_alloc_all_modules_enabled() {
    let mut rack = AudioRestorationRack::new(48_000.0).unwrap();
    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let v = 0.25 * (2.0 * PI * 440.0 * (i as f64 / 48_000.0)).sin() as f32;
        left[i] = v;
        right[i] = -v;
    }

    assert_no_alloc(|| {
        for _ in 0..64 {
            let _ = rack.process_block(&mut left, &mut right);
        }
    });
}

#[test]
fn rt_chunked_vs_offline_parity() {
    let sr = 48_000.0;
    let total = 2048;
    let mut in_l = vec![0.0_f32; total];
    let mut in_r = vec![0.0_f32; total];
    for n in 0..total {
        let t = n as f64 / sr;
        in_l[n] = (0.3 * (2.0 * PI * 440.0 * t).sin() + 0.1 * (2.0 * PI * 50.0 * t).sin()) as f32;
        in_r[n] = (0.3 * (2.0 * PI * 660.0 * t).sin() + 0.1 * (2.0 * PI * 50.0 * t).sin()) as f32;
    }

    let mut off_rack = AudioRestorationRack::new(sr).unwrap();
    let (off_l, off_r, _) = off_rack.render_offline_stereo(&in_l, &in_r).unwrap();

    for chunk_size in [64usize, 128usize, 256usize] {
        let mut rt_rack = AudioRestorationRack::new(sr).unwrap();
        let mut rt_l = in_l.clone();
        let mut rt_r = in_r.clone();
        let mut offset = 0usize;
        while offset < total {
            let end = (offset + chunk_size).min(total);
            let _ = rt_rack
                .process_block(&mut rt_l[offset..end], &mut rt_r[offset..end])
                .unwrap();
            offset = end;
        }

        let mut max_err = 0.0_f32;
        for n in 0..total {
            max_err = max_err
                .max((rt_l[n] - off_l[n]).abs())
                .max((rt_r[n] - off_r[n]).abs());
        }
        assert!(
            max_err <= 1.0e-6,
            "chunk {} parity err {} > 1e-6",
            chunk_size,
            max_err
        );
    }
}

#[test]
fn nan_inf_denormal_immunity() {
    let mut rack = AudioRestorationRack::new(48_000.0).unwrap();
    let mut left = vec![0.0_f32; 256];
    let mut right = vec![0.0_f32; 256];
    left[0] = f32::NAN;
    left[1] = f32::INFINITY;
    left[2] = f32::NEG_INFINITY;
    left[3] = 1.0e-40_f32;
    right[0] = f32::NEG_INFINITY;
    right[1] = f32::NAN;
    right[2] = f32::INFINITY;
    right[3] = -1.0e-40_f32;

    let tel = rack.process_block(&mut left, &mut right).unwrap();
    assert!(tel.sanitized_non_finite_count >= 6);
    assert!(left.iter().all(|v| v.is_finite()));
    assert!(right.iter().all(|v| v.is_finite()));
}
