use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;

use crate::vocal_align_dsp::{
    TimeWarpCurve, VocalAlignAnalyzer, VocalAlignDspConfig, VocalAlignDspError, VocalAlignWarper,
};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

fn synthesize_syllable_vocal(
    sample_rate: u32,
    syllable_starts_sec: &[f64],
    syllable_durs_sec: &[f64],
    total_sec: f64,
    f0_scale: f64,
    gain: f32,
    seed: u64,
) -> Vec<f32> {
    let total_samples = (total_sec * sample_rate as f64).round() as usize;
    let mut buf = vec![0.0_f32; total_samples];
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let sr = sample_rate as f64;

    for (idx, (&start_s, &dur_s)) in syllable_starts_sec
        .iter()
        .zip(syllable_durs_sec.iter())
        .enumerate()
    {
        let start_n = (start_s * sr).round().max(0.0) as usize;
        let dur_n = (dur_s * sr).round().max(1.0) as usize;
        let burst_n = ((0.024 * sr).round() as usize).min(dur_n / 3);
        let vowel_start = start_n + burst_n;
        let vowel_len = dur_n.saturating_sub(burst_n);

        let mut hp_prev = 0.0_f64;
        for k in 0..burst_n {
            let n = start_n + k;
            if n >= total_samples {
                break;
            }
            let env = (PI * k as f64 / burst_n.max(1) as f64).sin();
            let white = rng.next_f64_bipolar();
            let hp = white - 0.85 * hp_prev;
            hp_prev = white;
            let s = 0.55 * env * hp;
            buf[n] += (s as f32) * gain;
        }

        let base_f0 = (150.0 + ((idx % 4) as f64) * 28.0) * f0_scale;
        let f1 = 520.0 + ((idx % 3) as f64) * 140.0;
        let f2 = 1450.0 + ((idx % 4) as f64) * 220.0;
        for k in 0..vowel_len {
            let n = vowel_start + k;
            if n >= total_samples {
                break;
            }
            let t = k as f64 / sr;
            let attack = (k as f64 / (0.012 * sr)).min(1.0);
            let release = ((vowel_len - 1 - k) as f64 / (0.025 * sr)).min(1.0);
            let env = attack * release;
            let vib = 1.0 + 0.008 * (2.0 * PI * 5.2 * t).sin();
            let f0 = base_f0 * vib;
            let mut sum = 0.0_f64;
            for h in 1..=8 {
                let fh = f0 * h as f64;
                let w1 = (-((fh - f1) / 180.0).powi(2)).exp();
                let w2 = (-((fh - f2) / 280.0).powi(2)).exp();
                let amp = (0.35 / h as f64) + 0.55 * w1 + 0.35 * w2;
                sum += amp * (2.0 * PI * fh * t).sin();
            }
            buf[n] += (0.28 * env * sum) as f32 * gain;
        }
    }

    buf
}

fn envelope_xcorr_delay_ms(
    a: &[f32],
    b: &[f32],
    sample_rate: u32,
    hop: usize,
    max_lag_ms: f64,
) -> f64 {
    let n = a.len().min(b.len());
    let num_hops = n / hop;
    if num_hops < 4 {
        return 0.0;
    }
    let mut env_a = vec![0.0_f64; num_hops];
    let mut env_b = vec![0.0_f64; num_hops];
    for h in 0..num_hops {
        let s = h * hop;
        let mut sa = 0.0_f64;
        let mut sb = 0.0_f64;
        for k in 0..hop {
            sa += (a[s + k] as f64).abs();
            sb += (b[s + k] as f64).abs();
        }
        env_a[h] = sa / hop as f64;
        env_b[h] = sb / hop as f64;
    }

    let max_lag = ((max_lag_ms * 0.001 * sample_rate as f64) / hop as f64)
        .round()
        .max(1.0) as isize;
    let mut best_lag = 0_isize;
    let mut best_corr = f64::NEG_INFINITY;
    for lag in -max_lag..=max_lag {
        let mut dot = 0.0_f64;
        let mut ea = 0.0_f64;
        let mut eb = 0.0_f64;
        for (i, &va) in env_a.iter().enumerate().take(num_hops) {
            let j = i as isize + lag;
            if j < 0 || j >= num_hops as isize {
                continue;
            }
            let vb = env_b[j as usize];
            dot += va * vb;
            ea += va * va;
            eb += vb * vb;
        }
        let corr = dot / ((ea * eb).sqrt() + 1e-12);
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }

    (best_lag as f64) * (hop as f64) * 1000.0 / (sample_rate as f64)
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    let mut cfg = VocalAlignDspConfig::default();
    assert!(VocalAlignAnalyzer::new(cfg).is_ok());

    cfg.sample_rate = 1000;
    assert_eq!(
        VocalAlignAnalyzer::new(cfg).err(),
        Some(VocalAlignDspError::InvalidSampleRate(1000))
    );

    cfg = VocalAlignDspConfig::default();
    cfg.mel_bands = 2;
    assert_eq!(
        VocalAlignAnalyzer::new(cfg).err(),
        Some(VocalAlignDspError::InvalidMelBands(2))
    );

    cfg = VocalAlignDspConfig::default();
    cfg.slope_penalty = 0.5;
    assert_eq!(
        VocalAlignAnalyzer::new(cfg).err(),
        Some(VocalAlignDspError::InvalidSlopePenalty(0.5))
    );

    cfg = VocalAlignDspConfig::default();
    let Ok(mut analyzer) = VocalAlignAnalyzer::new(cfg) else {
        panic!("valid config must construct analyzer");
    };
    assert_eq!(
        analyzer.solve_warp_curve(&[], &[0.0; 128]).err(),
        Some(VocalAlignDspError::EmptyAudioInput)
    );

    let mut warper = VocalAlignWarper::default();
    assert_eq!(
        warper.prepare(48_000, 0).err(),
        Some(VocalAlignDspError::InvalidMaxBlockFrames(0))
    );
}

#[test]
fn twelve_syllable_alignment_meets_5ms_mean_and_p95_accuracy() {
    let sr = 48_000_u32;
    let total_sec = 5.4_f64;
    let num_syllables = 12_usize;

    let mut guide_starts = Vec::with_capacity(num_syllables);
    let mut guide_durs = Vec::with_capacity(num_syllables);
    let mut dub_starts = Vec::with_capacity(num_syllables);
    let mut dub_durs = Vec::with_capacity(num_syllables);

    let offsets_sec: [f64; 12] = [
        0.065, 0.105, 0.118, 0.080, 0.015, -0.055, -0.112, -0.090, -0.025, 0.045, 0.095, 0.030,
    ];
    let rate_scales: [f64; 12] = [
        1.10, 1.14, 0.92, 0.88, 0.90, 0.95, 1.12, 1.15, 1.08, 0.93, 0.87, 1.05,
    ];

    for i in 0..num_syllables {
        let g_start = 0.28 + (i as f64) * 0.40;
        let g_dur = 0.24;
        guide_starts.push(g_start);
        guide_durs.push(g_dur);
        dub_starts.push(g_start + offsets_sec[i]);
        dub_durs.push(g_dur * rate_scales[i]);
    }

    let guide = synthesize_syllable_vocal(sr, &guide_starts, &guide_durs, total_sec, 1.0, 1.0, 101);
    let dub = synthesize_syllable_vocal(sr, &dub_starts, &dub_durs, total_sec, 1.0, 0.72, 202);

    let cfg = VocalAlignDspConfig {
        sample_rate: sr,
        mel_bands: 16,
        hop_frames: 128,
        sakoe_chiba_radius_ms: 250.0,
        slope_penalty: 0.10,
        transient_protect_ms: 24.0,
        time_tightness: 1.0,
        pitch_tightness: 0.0,
        formant_preserve: 1.0,
    };

    let Ok(mut analyzer) = VocalAlignAnalyzer::new(cfg) else {
        panic!("analyzer init failed");
    };
    let Ok(curve) = analyzer.solve_warp_curve(&guide, &dub) else {
        panic!("solve_warp_curve failed");
    };

    let Ok(mut warper) = VocalAlignWarper::new(cfg) else {
        panic!("warper init failed");
    };
    assert!(warper.prepare(sr, BLOCK_FRAMES).is_ok());

    let mut aligned = vec![0.0_f32; guide.len()];
    warper.render_offline(&dub, &curve, &mut aligned);

    let mut per_syllable_err_ms = Vec::with_capacity(num_syllables);
    for i in 0..num_syllables {
        let win_start = ((guide_starts[i] - 0.08).max(0.0) * sr as f64) as usize;
        let win_end =
            ((guide_starts[i] + guide_durs[i] + 0.08) * sr as f64).min(guide.len() as f64) as usize;
        let lag_ms = envelope_xcorr_delay_ms(
            &guide[win_start..win_end],
            &aligned[win_start..win_end],
            sr,
            32,
            140.0,
        );
        per_syllable_err_ms.push(lag_ms.abs());
    }

    per_syllable_err_ms.sort_by(|a, b| a.total_cmp(b));
    let mean_err_ms = per_syllable_err_ms.iter().sum::<f64>() / (per_syllable_err_ms.len() as f64);
    let p95_idx = ((per_syllable_err_ms.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(per_syllable_err_ms.len() - 1);
    let p95_err_ms = per_syllable_err_ms[p95_idx];

    assert!(
        mean_err_ms <= 5.0,
        "mean residual delay {mean_err_ms:.3} ms exceeds 5.0 ms (errors={per_syllable_err_ms:?})"
    );
    assert!(
        p95_err_ms <= 5.0,
        "p95 residual delay {p95_err_ms:.3} ms exceeds 5.0 ms (errors={per_syllable_err_ms:?})"
    );

    let global_delay_ms = envelope_xcorr_delay_ms(&guide, &aligned, sr, 32, 160.0).abs();
    assert!(
        global_delay_ms <= 5.0,
        "global residual delay {global_delay_ms:.3} ms exceeds 5.0 ms"
    );
}

#[test]
fn transient_protection_locks_local_rate_within_tolerance() {
    let sr = 48_000_u32;
    let starts = [0.25, 0.70, 1.15, 1.60, 2.05, 2.50];
    let durs = [0.24; 6];
    let dub_starts = [0.33, 0.76, 1.10, 1.52, 2.13, 2.58];
    let dub_durs = [0.26, 0.21, 0.27, 0.22, 0.26, 0.21];

    let guide = synthesize_syllable_vocal(sr, &starts, &durs, 3.0, 1.0, 1.0, 303);
    let dub = synthesize_syllable_vocal(sr, &dub_starts, &dub_durs, 3.0, 1.0, 0.9, 404);

    let cfg = VocalAlignDspConfig::default();
    let Ok(mut analyzer) = VocalAlignAnalyzer::new(cfg) else {
        panic!("analyzer init failed");
    };
    let Ok(curve) = analyzer.solve_warp_curve(&guide, &dub) else {
        panic!("solve_warp_curve failed");
    };

    let transient_hops = curve.transient_flags.iter().filter(|&&f| f).count();
    assert!(
        transient_hops > 0,
        "expected plosive bursts to trigger transient protection flags"
    );

    for k in 0..curve.guide_to_dub_frames.len().saturating_sub(1) {
        if curve.transient_flags[k] && curve.transient_flags[k + 1] {
            let local_rate = (curve.guide_to_dub_frames[k + 1] - curve.guide_to_dub_frames[k])
                / (curve.hop_frames as f64);
            assert!(
                (local_rate - 1.0).abs() <= 0.02,
                "transient hop {k} rate {local_rate:.4} deviated from 1.0 by more than 0.02"
            );
        }
    }
}

#[test]
fn rt_render_block_zero_alloc_for_1000_blocks_and_matches_offline_within_1e6() {
    let sr = 48_000_u32;
    let total_blocks = 1000_usize;
    let total_samples = total_blocks * BLOCK_FRAMES;
    let total_sec = (total_samples as f64) / (sr as f64);

    let starts = [0.20, 0.65, 1.10, 1.55, 2.00, 2.35];
    let durs = [0.24; 6];
    let dub_starts = [0.28, 0.71, 1.04, 1.49, 2.07, 2.41];
    let dub_durs = [0.26, 0.22, 0.26, 0.22, 0.25, 0.21];

    let guide = synthesize_syllable_vocal(sr, &starts, &durs, total_sec, 1.0, 1.0, 505);
    let dub = synthesize_syllable_vocal(sr, &dub_starts, &dub_durs, total_sec, 0.96, 0.95, 606);

    let cfg = VocalAlignDspConfig {
        sample_rate: sr,
        pitch_tightness: 0.75,
        formant_preserve: 1.0,
        ..VocalAlignDspConfig::default()
    };

    let Ok(mut analyzer) = VocalAlignAnalyzer::new(cfg) else {
        panic!("analyzer init failed");
    };
    let Ok(curve) = analyzer.solve_warp_curve(&guide, &dub) else {
        panic!("solve_warp_curve failed");
    };
    let Ok(pitch_contour) = analyzer.solve_pitch_contour(&guide, &dub, &curve) else {
        panic!("solve_pitch_contour failed");
    };

    let Ok(mut rt_warper) = VocalAlignWarper::new(cfg) else {
        panic!("rt warper init failed");
    };
    assert!(rt_warper.prepare(sr, BLOCK_FRAMES).is_ok());
    rt_warper.set_pitch_contour(&pitch_contour);

    let mut rt_out = vec![0.0_f32; total_samples];
    let mut block_buf = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for blk in 0..total_blocks {
            let start_frame = (blk * BLOCK_FRAMES) as u64;
            rt_warper.render_block(&dub, &curve, start_frame, &mut block_buf);
            let dst = &mut rt_out[blk * BLOCK_FRAMES..(blk + 1) * BLOCK_FRAMES];
            dst.copy_from_slice(&block_buf);
        }
    });

    let Ok(mut offline_warper) = VocalAlignWarper::new(cfg) else {
        panic!("offline warper init failed");
    };
    assert!(offline_warper.prepare(sr, BLOCK_FRAMES).is_ok());
    offline_warper.set_pitch_contour(&pitch_contour);

    let mut offline_out = vec![0.0_f32; total_samples];
    offline_warper.render_offline(&dub, &curve, &mut offline_out);

    let mut max_diff = 0.0_f32;
    let mut energy = 0.0_f64;
    for (i, (&r, &o)) in rt_out.iter().zip(offline_out.iter()).enumerate() {
        assert!(r.is_finite(), "non-finite RT sample at {i}");
        assert!(o.is_finite(), "non-finite offline sample at {i}");
        let diff = (r - o).abs();
        if diff > max_diff {
            max_diff = diff;
        }
        energy += (r as f64) * (r as f64);
    }

    assert!(energy > 1.0, "rendered audio should be non-silent");
    assert!(
        max_diff <= 1e-6,
        "RT vs offline max diff {max_diff:e} exceeds 1e-6"
    );
}

#[test]
fn zero_tightness_preserves_identity_and_non_finite_inputs_stay_clean() {
    let sr = 48_000_u32;
    let n = 4096_usize;
    let mut dub = vec![0.0_f32; n];
    for (i, s) in dub.iter_mut().enumerate() {
        *s = (2.0 * PI * 220.0 * (i as f64) / (sr as f64)).sin() as f32 * 0.5;
    }
    let mut dirty = dub.clone();
    dirty[100] = f32::NAN;
    dirty[200] = f32::INFINITY;
    dirty[300] = 1e-35;

    let cfg = VocalAlignDspConfig {
        sample_rate: sr,
        time_tightness: 0.0,
        ..VocalAlignDspConfig::default()
    };
    let Ok(mut analyzer) = VocalAlignAnalyzer::new(cfg) else {
        panic!("analyzer init failed");
    };
    let Ok(curve) = analyzer.solve_warp_curve(&dub, &dirty) else {
        panic!("solve_warp_curve failed");
    };
    for &off in &curve.offset_ms_per_hop {
        assert!(
            off.abs() <= 1e-4,
            "expected 0 offset at tightness=0, got {off}"
        );
    }

    let Ok(mut warper) = VocalAlignWarper::new(cfg) else {
        panic!("warper init failed");
    };
    assert!(warper.prepare(sr, BLOCK_FRAMES).is_ok());

    let mut out = vec![0.0_f32; n];
    warper.render_offline(&dirty, &curve, &mut out);
    for (i, &v) in out.iter().enumerate() {
        assert!(v.is_finite(), "output sample {i} is not finite");
        assert!(
            v == 0.0 || v.abs() >= 1e-18,
            "denormal leaked at sample {i}: {v:e}"
        );
    }

    let empty_curve = TimeWarpCurve {
        sample_rate: sr,
        hop_frames: 128,
        guide_to_dub_frames: Vec::new(),
        offset_ms_per_hop: Vec::new(),
        transient_flags: Vec::new(),
    };
    let mut zero_out = [1.0_f32; BLOCK_FRAMES];
    warper.render_block(&dub, &empty_curve, 0, &mut zero_out);
    assert!(zero_out.iter().all(|&x| x == 0.0));
}
