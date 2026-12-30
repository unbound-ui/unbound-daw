use std::f64::consts::{PI, TAU};
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::RenderSeed;

use super::{
    BrickwallLimiterConfig, FOLEY_DSP_LAYER_COUNT, FoleyDspError, FoleyImpactDspConfig,
    FoleyImpactEngine, LayerToneConfig, MAX_PHASE_SHIFT_SAMPLES, MultibandTransientConfig,
    MultibandTransientShaper, SubImpactSynthConfig, SubImpactSynthesizer, TruePeakBrickwallLimiter,
    db_to_linear, estimate_layer_phase_alignment, linear_to_db, measure_stereo_true_peak_dbtp,
};

fn sine_wave(freq_hz: f64, sample_rate_hz: f64, len: usize, amp: f64) -> Vec<f32> {
    (0..len)
        .map(|n| (amp * (TAU * freq_hz * (n as f64) / sample_rate_hz).sin()) as f32)
        .collect()
}

fn rms_slice(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&x| (x as f64) * (x as f64)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn goertzel_magnitude(samples: &[f64], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TAU * freq_hz / sample_rate_hz;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &x) in samples.iter().enumerate() {
        let angle = omega * (i as f64);
        re += x * angle.cos();
        im -= x * angle.sin();
    }
    2.0 * (re * re + im * im).sqrt() / (n as f64)
}

fn estimate_dominant_freq_hz(samples: &[f64], sample_rate_hz: f64, f_min: f64, f_max: f64) -> f64 {
    let mut best_freq = f_min;
    let mut best_mag = -1.0_f64;
    let mut f = f_min;
    while f <= f_max {
        let mag = goertzel_magnitude(samples, f, sample_rate_hz);
        if mag > best_mag {
            best_mag = mag;
            best_freq = f;
        }
        f += 0.5;
    }
    best_freq
}

#[test]
fn lr4_three_band_bypass_flatness_within_0_05_db() {
    let fs = 48_000.0;
    let cfg = MultibandTransientConfig::default();
    let test_freqs = [
        40.0, 100.0, 200.0, 500.0, 1_200.0, 2_800.0, 6_000.0, 12_000.0,
    ];

    for &freq in &test_freqs {
        let mut shaper = match MultibandTransientShaper::new(cfg, fs) {
            Ok(s) => s,
            Err(e) => panic!("unexpected init error: {e}"),
        };
        let settle = 12_000usize;
        let cycles = (freq * 0.25_f64).round().max(4.0);
        let measure_len = ((cycles * fs) / freq).round() as usize;
        let total = settle + measure_len;
        let mut in_sq = 0.0_f64;
        let mut out_sq = 0.0_f64;

        for n in 0..total {
            let x = 0.5 * (TAU * freq * (n as f64) / fs).sin();
            let (yl, _) = shaper.process_sample(x, x);
            if n >= settle {
                in_sq += x * x;
                out_sq += yl * yl;
            }
        }

        let gain_db = 10.0 * (out_sq / in_sq).log10();
        assert!(
            gain_db.abs() <= 0.05,
            "LR4 flatness violated at {freq} Hz: {gain_db:.4} dB"
        );
    }
}

#[test]
fn multiband_transient_shaper_boosts_high_attack_and_preserves_steady_low_sine() {
    let fs = 48_000.0;
    let neutral_cfg = MultibandTransientConfig::default();
    let boosted_cfg = MultibandTransientConfig {
        high_attack_db: 6.0,
        ..MultibandTransientConfig::default()
    };

    let mut shaper_neutral = match MultibandTransientShaper::new(neutral_cfg, fs) {
        Ok(s) => s,
        Err(e) => panic!("unexpected init error: {e}"),
    };
    let mut shaper_boosted = match MultibandTransientShaper::new(boosted_cfg, fs) {
        Ok(s) => s,
        Err(e) => panic!("unexpected init error: {e}"),
    };

    let first_10ms = (0.010 * fs) as usize;
    let mut peak_neutral = 0.0_f64;
    let mut peak_boosted = 0.0_f64;
    for n in 0..first_10ms {
        let t = (n as f64) / fs;
        let burst = 0.3 * (-t / 0.008).exp() * (TAU * 6_000.0 * t).sin();
        let (yn, _) = shaper_neutral.process_sample(burst, burst);
        let (yb, _) = shaper_boosted.process_sample(burst, burst);
        peak_neutral = peak_neutral.max(yn.abs());
        peak_boosted = peak_boosted.max(yb.abs());
    }
    let boost_db = 20.0 * (peak_boosted / peak_neutral.max(1e-12)).log10();
    assert!(
        boost_db >= 3.5,
        "expected >= 3.5 dB high attack boost, got {boost_db:.3} dB"
    );

    shaper_neutral.reset();
    shaper_boosted.reset();
    let total = 24_000;
    let settle = 12_000;
    let mut low_neutral_sq = 0.0_f64;
    let mut low_boosted_sq = 0.0_f64;
    for n in 0..total {
        let x = 0.4 * (TAU * 80.0 * (n as f64) / fs).sin();
        let (yn, _) = shaper_neutral.process_sample(x, x);
        let (yb, _) = shaper_boosted.process_sample(x, x);
        if n >= settle {
            low_neutral_sq += yn * yn;
            low_boosted_sq += yb * yb;
        }
    }
    let low_dev_db = 10.0 * (low_boosted_sq / low_neutral_sq.max(1e-18)).log10();
    assert!(
        low_dev_db.abs() <= 0.2,
        "steady low sine deviation exceeded 0.2 dB: {low_dev_db:.4} dB"
    );
}

#[test]
fn sub_impact_synth_pitch_sweep_harmonics_and_zero_dc() {
    let fs = 48_000.0;
    let base_cfg = SubImpactSynthConfig {
        enabled: true,
        start_freq_hz: 140.0,
        end_freq_hz: 40.0,
        pitch_decay_ms: 60.0,
        attack_ms: 1.5,
        amp_decay_ms: 200.0,
        harmonic_drive: 0.0,
        click_mix: 0.0,
        gain_db: 0.0,
    };
    let driven_cfg = SubImpactSynthConfig {
        harmonic_drive: 0.6,
        ..base_cfg
    };

    let mut clean_synth = match SubImpactSynthesizer::new(base_cfg, fs, RenderSeed::new(42)) {
        Ok(s) => s,
        Err(e) => panic!("unexpected init error: {e}"),
    };
    let mut driven_synth = match SubImpactSynthesizer::new(driven_cfg, fs, RenderSeed::new(42)) {
        Ok(s) => s,
        Err(e) => panic!("unexpected init error: {e}"),
    };

    clean_synth.trigger(1.0);
    driven_synth.trigger(1.0);

    let total = (1.8 * fs) as usize;
    let mut clean_buf = Vec::with_capacity(total);
    let mut driven_buf = Vec::with_capacity(total);
    for _ in 0..total {
        clean_buf.push(clean_synth.next_sample());
        driven_buf.push(driven_synth.next_sample());
    }

    let head_len = (0.020 * fs) as usize;
    let head_freq = estimate_dominant_freq_hz(&clean_buf[..head_len], fs, 60.0, 170.0);
    assert!(
        (90.0..=145.0).contains(&head_freq),
        "expected first 20 ms dominant freq in 90..145 Hz, got {head_freq:.2} Hz"
    );

    let tail_start = (0.200 * fs) as usize;
    let tail_end = (0.400 * fs) as usize;
    let tail_freq = estimate_dominant_freq_hz(&clean_buf[tail_start..tail_end], fs, 25.0, 70.0);
    assert!(
        (38.0..=44.0).contains(&tail_freq),
        "expected tail dominant freq in 38..44 Hz, got {tail_freq:.2} Hz"
    );

    let clean_h2 = goertzel_magnitude(&clean_buf[tail_start..tail_end], tail_freq * 2.0, fs);
    let clean_h3 = goertzel_magnitude(&clean_buf[tail_start..tail_end], tail_freq * 3.0, fs);
    let driven_h2 = goertzel_magnitude(&driven_buf[tail_start..tail_end], tail_freq * 2.0, fs);
    let driven_h3 = goertzel_magnitude(&driven_buf[tail_start..tail_end], tail_freq * 3.0, fs);
    assert!(
        driven_h2 > clean_h2 * 5.0 && driven_h3 > clean_h3 * 5.0,
        "expected strong 2nd/3rd harmonics with drive=0.6: clean=({clean_h2:.5},{clean_h3:.5}) driven=({driven_h2:.5},{driven_h3:.5})"
    );

    let dc_offset: f64 = driven_buf.iter().sum::<f64>() / (driven_buf.len() as f64);
    assert!(
        dc_offset.abs() < 1e-4,
        "expected |DC| < 1e-4, got {dc_offset:.6}"
    );
}

#[test]
fn phase_alignment_detects_exact_19_sample_delay_and_polarity_inversion() {
    let fs = 48_000.0;
    let len = 1024;
    let mut reference = vec![0.0_f32; len];
    for (n, slot) in reference.iter_mut().enumerate() {
        let t = (n as f64 - 200.0) / fs;
        let env = (-((n as f64 - 200.0) / 10.0).powi(2)).exp();
        *slot = (env * (TAU * 1_500.0 * t).cos()) as f32;
    }

    let delay = 19usize;
    let mut target = vec![0.0_f32; len];
    for n in delay..len {
        target[n] = -reference[n - delay];
    }

    let est = match estimate_layer_phase_alignment(&reference, &target, 64) {
        Ok(e) => e,
        Err(e) => panic!("unexpected phase align error: {e}"),
    };
    assert_eq!(est.optimal_shift_samples, -19);
    assert!(est.invert_polarity);
    assert!(est.peak_correlation > 0.99);
    assert!(
        est.energy_gain_db >= 5.5,
        "expected >= 5.5 dB peak energy gain, got {:.3} dB",
        est.energy_gain_db
    );
}

#[test]
fn true_peak_brickwall_limiter_enforces_ceiling_on_overload_and_intersample_peaks() {
    let fs = 48_000.0;
    let cfg = BrickwallLimiterConfig {
        enabled: true,
        ceiling_dbtp: -1.0,
        lookahead_ms: 1.5,
        release_ms: 80.0,
    };
    let mut limiter = match TruePeakBrickwallLimiter::new(cfg, fs) {
        Ok(l) => l,
        Err(e) => panic!("unexpected limiter init error: {e}"),
    };

    let gain_plus_9db = db_to_linear(9.0);
    let len = 4_096;
    let mut out_l = vec![0.0_f32; len];
    let mut out_r = vec![0.0_f32; len];

    for n in 0..len {
        let intersample_l = gain_plus_9db * (0.5 * PI * (n as f64) + 0.25 * PI).sin();
        let transient_env = if (500..900).contains(&n) {
            (-((n - 500) as f64) / 80.0).exp()
        } else {
            0.0
        };
        let composite_r = gain_plus_9db * transient_env * (TAU * 2_200.0 * (n as f64) / fs).sin()
            + 0.8 * intersample_l;
        let (yl, yr, _gr) = limiter.process_sample(intersample_l, composite_r);
        out_l[n] = yl as f32;
        out_r[n] = yr as f32;
    }

    let measured_tp_dbtp = measure_stereo_true_peak_dbtp(&out_l, &out_r);
    assert!(
        measured_tp_dbtp <= -0.95,
        "true peak exceeded -0.95 dBTP: {measured_tp_dbtp:.4} dBTP"
    );
    assert!(
        measured_tp_dbtp >= -2.5,
        "limiter over-attenuated signal unexpectedly: {measured_tp_dbtp:.4} dBTP"
    );
}

#[test]
fn rt_hot_path_zero_alloc_under_assert_no_alloc() {
    let mut cfg = FoleyImpactDspConfig::default();
    cfg.layers[0].delay_samples_frac = 12.75;
    cfg.layers[1].delay_samples_frac = 3.25;
    cfg.layers[1].polarity_invert = true;
    cfg.layers[2].pan = -0.35;
    cfg.layers[3].pan = 0.4;
    cfg.transient.high_attack_db = 5.0;
    cfg.transient.low_sustain_db = -3.0;

    let mut engine = match FoleyImpactEngine::new(cfg, RenderSeed::new(777)) {
        Ok(e) => e,
        Err(e) => panic!("unexpected engine init error: {e}"),
    };
    let tone = LayerToneConfig {
        hpf_enabled: true,
        hpf_cutoff_hz: 60.0,
        lpf_enabled: true,
        lpf_cutoff_hz: 14_000.0,
        pitch_semitones: 1.5,
    };
    if let Err(e) = engine.set_layer_tone(0, tone) {
        panic!("unexpected tone error: {e}");
    }

    let block = 128usize;
    let in0 = sine_wave(1_200.0, 48_000.0, block, 0.5);
    let in1 = sine_wave(440.0, 48_000.0, block, 0.4);
    let in2 = sine_wave(2_600.0, 48_000.0, block, 0.3);
    let in3 = sine_wave(95.0, 48_000.0, block, 0.5);
    let mut out_l = vec![0.0_f32; block];
    let mut out_r = vec![0.0_f32; block];

    engine.trigger_sub_impact(0.95);
    assert_no_alloc(|| {
        for _ in 0..512 {
            let res = engine.process_block(
                [&in0, &in1, &in2, &in3],
                [&in0, &in1, &in2, &in3],
                &mut out_l,
                &mut out_r,
            );
            assert!(res.is_ok());
        }
    });
}

#[test]
fn rt_chunked_matches_offline_within_1e_6_for_all_block_sizes() {
    let fs = 48_000.0;
    let total_frames = 2_048usize;
    let trigger_frame = 64usize;

    let mut cfg = FoleyImpactDspConfig::default();
    cfg.layers[0].delay_samples_frac = 7.35;
    cfg.layers[1].delay_samples_frac = 19.5;
    cfg.layers[1].polarity_invert = true;
    cfg.layers[2].pan = -0.25;
    cfg.layers[3].pan = 0.5;
    cfg.transient.high_attack_db = 4.5;
    cfg.transient.mid_sustain_db = 2.0;
    cfg.sub_synth.harmonic_drive = 0.55;
    cfg.sub_synth.click_mix = 0.25;

    let l0 = sine_wave(3_200.0, fs, total_frames, 0.45);
    let l1 = sine_wave(620.0, fs, total_frames, 0.35);
    let l2 = sine_wave(1_100.0, fs, total_frames, 0.3);
    let l3 = sine_wave(110.0, fs, total_frames, 0.4);
    let r0 = sine_wave(3_150.0, fs, total_frames, 0.45);
    let r1 = sine_wave(615.0, fs, total_frames, 0.35);
    let r2 = sine_wave(1_090.0, fs, total_frames, 0.3);
    let r3 = sine_wave(112.0, fs, total_frames, 0.4);

    let seed = RenderSeed::new(12_345);
    let mut offline_engine = match FoleyImpactEngine::new(cfg, seed) {
        Ok(e) => e,
        Err(e) => panic!("unexpected init error: {e}"),
    };
    let (off_l, off_r, _off_tel) = match offline_engine.render_offline(
        [&l0, &l1, &l2, &l3],
        [&r0, &r1, &r2, &r3],
        Some(trigger_frame),
    ) {
        Ok(v) => v,
        Err(e) => panic!("unexpected offline error: {e}"),
    };

    for &block_size in &[32usize, 64, 128, 256, 512] {
        let mut rt_engine = match FoleyImpactEngine::new(cfg, seed) {
            Ok(e) => e,
            Err(e) => panic!("unexpected init error: {e}"),
        };
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        let mut offset = 0usize;
        while offset < total_frames {
            let mut end = (offset + block_size).min(total_frames);
            if offset < trigger_frame && end > trigger_frame {
                end = trigger_frame;
            }
            if offset == trigger_frame {
                rt_engine.trigger_sub_impact(1.0);
            }
            let res = rt_engine.process_block(
                [
                    &l0[offset..end],
                    &l1[offset..end],
                    &l2[offset..end],
                    &l3[offset..end],
                ],
                [
                    &r0[offset..end],
                    &r1[offset..end],
                    &r2[offset..end],
                    &r3[offset..end],
                ],
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            );
            assert!(res.is_ok());
            offset = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff.max((off_l[i] - rt_l[i]).abs());
            max_diff = max_diff.max((off_r[i] - rt_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "block_size={block_size} exceeded 1e-6 parity: max_abs_diff={max_diff}"
        );
    }
}

#[test]
fn denormal_nan_and_inf_inputs_are_firewalled_and_engine_recovers() {
    let cfg = FoleyImpactDspConfig::default();
    let mut engine = match FoleyImpactEngine::new(cfg, RenderSeed::new(99)) {
        Ok(e) => e,
        Err(e) => panic!("unexpected init error: {e}"),
    };

    let len = 256usize;
    let mut poison = vec![0.0_f32; len];
    for (i, slot) in poison.iter_mut().enumerate() {
        *slot = match i % 4 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            _ => 1e-38_f32,
        };
    }
    let zeros = vec![0.0_f32; len];
    let mut out_l = vec![0.0_f32; len];
    let mut out_r = vec![0.0_f32; len];

    let tel = match engine.process_block(
        [&poison, &poison, &zeros, &zeros],
        [&poison, &zeros, &poison, &zeros],
        &mut out_l,
        &mut out_r,
    ) {
        Ok(t) => t,
        Err(e) => panic!("unexpected error on poison block: {e}"),
    };
    assert!(tel.output_sample_peak_dbfs.is_finite());
    assert!(tel.output_true_peak_dbtp.is_finite());
    for (&l, &r) in out_l.iter().zip(out_r.iter()) {
        assert!(l.is_finite() && r.is_finite());
        assert!(l == 0.0 || l.abs() >= 1e-24);
        assert!(r == 0.0 || r.abs() >= 1e-24);
    }

    let clean = sine_wave(440.0, 48_000.0, len, 0.4);
    let _ = engine.process_block(
        [&clean, &zeros, &zeros, &zeros],
        [&clean, &zeros, &zeros, &zeros],
        &mut out_l,
        &mut out_r,
    );
    assert!(rms_slice(&out_l) > 0.05);
}

#[test]
fn per_layer_hpf_lpf_and_pitch_fine_tuning_work_in_engine() {
    let fs = 48_000.0;
    let mut cfg = FoleyImpactDspConfig::default();
    cfg.sub_synth.enabled = false;
    cfg.transient.enabled = false;
    cfg.limiter.enabled = false;

    let mut engine = match FoleyImpactEngine::new(cfg, RenderSeed::new(7)) {
        Ok(e) => e,
        Err(e) => panic!("unexpected init error: {e}"),
    };
    let tone = LayerToneConfig {
        hpf_enabled: true,
        hpf_cutoff_hz: 1_000.0,
        lpf_enabled: true,
        lpf_cutoff_hz: 4_000.0,
        pitch_semitones: 0.0,
    };
    assert!(engine.set_layer_tone(0, tone).is_ok());

    let len = 4_096usize;
    let low_sig = sine_wave(100.0, fs, len, 0.5);
    let mid_sig = sine_wave(2_000.0, fs, len, 0.5);
    let zeros = vec![0.0_f32; len];

    let (out_low, _, _) = match engine.render_offline(
        [&low_sig, &zeros, &zeros, &zeros],
        [&low_sig, &zeros, &zeros, &zeros],
        None,
    ) {
        Ok(v) => v,
        Err(e) => panic!("unexpected render error: {e}"),
    };
    engine.reset(RenderSeed::new(7));
    let (out_mid, _, _) = match engine.render_offline(
        [&mid_sig, &zeros, &zeros, &zeros],
        [&mid_sig, &zeros, &zeros, &zeros],
        None,
    ) {
        Ok(v) => v,
        Err(e) => panic!("unexpected render error: {e}"),
    };

    let low_db = linear_to_db(rms_slice(&out_low[1024..]));
    let mid_db = linear_to_db(rms_slice(&out_mid[1024..]));
    assert!(
        mid_db - low_db >= 20.0,
        "expected >= 20 dB HPF attenuation at 100 Hz vs 2 kHz: low={low_db:.2} dB mid={mid_db:.2} dB"
    );
}

#[test]
fn config_and_buffer_validation_fail_fast() {
    let bad_sr = FoleyImpactDspConfig {
        sample_rate_hz: 1_000.0,
        ..FoleyImpactDspConfig::default()
    };
    assert!(matches!(
        FoleyImpactEngine::new(bad_sr, RenderSeed::new(1)),
        Err(FoleyDspError::InvalidSampleRate { .. })
    ));

    let mut bad_xover = FoleyImpactDspConfig::default();
    bad_xover.transient.low_crossover_hz = 3_000.0;
    bad_xover.transient.high_crossover_hz = 2_000.0;
    assert!(matches!(
        FoleyImpactEngine::new(bad_xover, RenderSeed::new(1)),
        Err(FoleyDspError::InvalidCrossover { .. })
    ));

    let mut bad_nan = FoleyImpactDspConfig::default();
    bad_nan.layers[0].gain_linear = f64::NAN;
    assert!(matches!(
        FoleyImpactEngine::new(bad_nan, RenderSeed::new(1)),
        Err(FoleyDspError::NonFiniteParam { .. })
    ));

    assert!(matches!(
        estimate_layer_phase_alignment(&[], &[0.0], 16),
        Err(FoleyDspError::EmptyAnalysisBuffer)
    ));
    assert!(matches!(
        estimate_layer_phase_alignment(&[0.0], &[0.0], MAX_PHASE_SHIFT_SAMPLES + 1),
        Err(FoleyDspError::InvalidMaxShift { .. })
    ));

    let mut engine =
        match FoleyImpactEngine::new(FoleyImpactDspConfig::default(), RenderSeed::new(1)) {
            Ok(e) => e,
            Err(e) => panic!("unexpected init error: {e}"),
        };
    let a = vec![0.0_f32; 64];
    let b = vec![0.0_f32; 32];
    let mut out_l = vec![0.0_f32; 64];
    let mut out_r = vec![0.0_f32; 64];
    assert!(matches!(
        engine.process_block([&a, &b, &a, &a], [&a, &a, &a, &a], &mut out_l, &mut out_r),
        Err(FoleyDspError::BufferLengthMismatch { .. })
    ));
    assert!(matches!(
        engine.set_layer_tone(FOLEY_DSP_LAYER_COUNT, LayerToneConfig::default()),
        Err(FoleyDspError::InvalidLayerIndex { .. })
    ));
}

#[test]
fn source_hygiene_zero_comments_zero_unsafe_zero_hashmap_zero_prod_panics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("foley_impact_dsp");
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let forbidden_all = [
        line_comment,
        block_comment,
        "unsafe ",
        "unsafe{",
        "extern ",
        "HashMap",
        "HashSet",
    ];
    let forbidden_prod = [
        ".unwrap(",
        ".expect(",
        "panic!(",
        "todo!(",
        "unimplemented!(",
    ];

    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) => panic!("failed to read foley_impact_dsp dir: {e}"),
    };
    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let src = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => panic!("failed to read {filename}: {e}"),
        };
        checked += 1;

        for token in &forbidden_all {
            if filename == "tests.rs"
                && (*token == "unsafe "
                    || *token == "unsafe{"
                    || *token == "extern "
                    || *token == "HashMap"
                    || *token == "HashSet")
            {
                continue;
            }
            assert!(
                !src.contains(token),
                "forbidden token '{token}' found in {filename}"
            );
        }
        if filename != "tests.rs" {
            for token in &forbidden_prod {
                assert!(
                    !src.contains(token),
                    "forbidden prod token '{token}' found in {filename}"
                );
            }
        }
    }
    assert!(checked >= 8, "expected >= 8 .rs files, checked {checked}");
}
