use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::amp_sim::{
    AmpHeadConfig, AmpSimError, HiirOversampler, OversamplingRate, PowerSupplySag,
    PowerSupplySagConfig, ToneStack, ToneStackParams, ToneStackTopology, WhiteBoxAmpHead,
    db_to_linear, linear_to_db,
};

fn goertzel_magnitude(samples: &[f64], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len() as f64;
    let omega = TAU * freq_hz / sample_rate_hz;
    let mut real = 0.0_f64;
    let mut imag = 0.0_f64;
    for (i, &s) in samples.iter().enumerate() {
        let angle = omega * (i as f64);
        real += s * angle.cos();
        imag -= s * angle.sin();
    }
    2.0 * (real * real + imag * imag).sqrt() / n
}

fn measure_hann_dft_power_db(samples: &[f64], bin: usize) -> f64 {
    let n = samples.len();
    let omega = TAU * (bin as f64) / (n as f64);
    let mut real = 0.0_f64;
    let mut imag = 0.0_f64;
    let mut win_sum = 0.0_f64;
    for (i, &s) in samples.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * (i as f64) / (n as f64)).cos();
        win_sum += w;
        let sw = s * w;
        let angle = omega * (i as f64);
        real += sw * angle.cos();
        imag -= sw * angle.sin();
    }
    let amp = 2.0 * (real * real + imag * imag).sqrt() / win_sum;
    linear_to_db(amp)
}

#[test]
fn hiir_oversampler_passband_ripple_and_stopband_rejection() {
    let fs = 48_000.0_f64;
    for rate in [OversamplingRate::X4, OversamplingRate::X8] {
        let test_freqs = [
            20.0, 50.0, 200.0, 1_000.0, 4_000.0, 10_000.0, 14_000.0, 18_000.0,
        ];
        for &freq in &test_freqs {
            let mut os = HiirOversampler::new(rate);
            let period_samples = (fs / freq).round() as usize;
            let measure_len = period_samples.max(2_400);
            let settle = 1_024;
            let total = settle + measure_len;
            let mut out = Vec::with_capacity(measure_len);
            for i in 0..total {
                let x = (TAU * freq * (i as f64) / fs).sin();
                let y = os.process_sample_with(x, |s| s);
                if i >= settle {
                    out.push(y);
                }
            }
            let mag = goertzel_magnitude(&out, freq, fs);
            let mag_db = linear_to_db(mag);
            assert!(
                mag_db.abs() <= 0.05,
                "rate={rate:?} freq={freq} Hz passband ripple {mag_db:.5} dB exceeded +-0.05 dB"
            );
        }

        let mut os = HiirOversampler::new(rate);
        let os_fs = fs * rate.factor_f64();
        let stopband_freqs = [30_000.0, 34_000.0, 40_000.0, 46_000.0];
        for &stop_freq in &stopband_freqs {
            os.reset();
            let total_base = 2_048;
            let settle_base = 512;
            let factor = rate.factor();
            let mut max_abs = 0.0_f64;
            for i in 0..total_base {
                let mut buf = [0.0_f64; 8];
                for (k, slot) in buf.iter_mut().take(factor).enumerate() {
                    let sample_idx = (i * factor + k) as f64;
                    *slot = (TAU * stop_freq * sample_idx / os_fs).sin();
                }
                let y = os.downsample_sample(&buf);
                if i >= settle_base {
                    max_abs = max_abs.max(y.abs());
                }
            }
            let rej_db = -linear_to_db(max_abs);
            assert!(
                rej_db >= 78.0,
                "rate={rate:?} stop_freq={stop_freq} Hz rejection {rej_db:.2} dB < 78 dB"
            );
        }
    }
}

#[test]
fn modern_lead_antialiasing_8x_and_4x_thresholds() {
    let fs = 48_000.0_f64;
    let amp = db_to_linear(-3.0);
    let freq_hz = 10_000.0_f64;
    let n_fft = 4_800_usize;
    let settle = 4_800_usize;
    let total = settle + n_fft;

    let mut input = vec![0.0_f32; total];
    for (i, slot) in input.iter_mut().enumerate() {
        *slot = (amp * (TAU * freq_hz * (i as f64) / fs).sin()) as f32;
    }

    for (rate, max_alias_db) in [
        (OversamplingRate::X8, -72.0_f64),
        (OversamplingRate::X4, -60.0_f64),
    ] {
        let mut cfg = AmpHeadConfig::modern_lead();
        cfg.oversampling = rate;
        cfg.gain = 0.90;
        cfg.noise_gate_enabled = false;

        let head = WhiteBoxAmpHead::new(cfg, fs).expect("valid config");
        let output = head
            .process_mono_offline(&input)
            .expect("offline process succeeds");
        let window: Vec<f64> = output[settle..total]
            .iter()
            .map(|&v| f64::from(v))
            .collect();

        let fund_bin = ((freq_hz / fs) * (n_fft as f64)).round() as usize;
        let second_harm_bin = ((20_000.0 / fs) * (n_fft as f64)).round() as usize;
        let fund_db = measure_hann_dft_power_db(&window, fund_bin);

        let mut alias_power_sum = 0.0_f64;
        for bin in 4..(n_fft / 2) {
            let near_fund = bin.abs_diff(fund_bin) <= 6;
            let near_second = bin.abs_diff(second_harm_bin) <= 6;
            if near_fund || near_second {
                continue;
            }
            let bin_db = measure_hann_dft_power_db(&window, bin);
            let lin = db_to_linear(bin_db);
            alias_power_sum += lin * lin;
        }
        let alias_rms_db = linear_to_db(alias_power_sum.sqrt());
        let rel_alias_db = alias_rms_db - fund_db;
        assert!(
            rel_alias_db <= max_alias_db,
            "rate={rate:?} rel_alias_db={rel_alias_db:.2} dB (fund={fund_db:.2} dB, alias={alias_rms_db:.2} dB) exceeded {max_alias_db:.2} dB"
        );
    }
}

#[test]
fn rt_zero_allocation_512_blocks() {
    let fs = 48_000.0_f64;
    let configs = [
        AmpHeadConfig::american_clean(),
        AmpHeadConfig::british_crunch(),
        AmpHeadConfig::modern_lead(),
        AmpHeadConfig::classic_bass_di(),
    ];
    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    for (i, sample) in in_l.iter_mut().enumerate() {
        let v = (0.5 * (TAU * 220.0 * (i as f64) / fs).sin()) as f32;
        *sample = v;
        in_r[i] = v * 0.9;
    }

    for mut cfg in configs {
        cfg.oversampling = OversamplingRate::X8;
        let mut head = WhiteBoxAmpHead::new(cfg, fs).expect("valid config");
        assert_no_alloc(|| {
            for _ in 0..512 {
                let res = head.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
                assert!(res.is_ok());
            }
        });
        assert!(out_l.iter().all(|v| v.is_finite()));
        assert!(out_r.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn rt_block_and_offline_deterministic_parity_and_dc_floor() {
    let fs = 48_000.0_f64;
    let total_frames = BLOCK_FRAMES * 125;
    let mut in_l = vec![0.0_f32; total_frames];
    let mut in_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = (i as f64) / fs;
        in_l[i] = (0.45 * (TAU * 120.0 * t).sin() + 0.25 * (TAU * 360.0 * t).sin()) as f32;
        in_r[i] = (0.40 * (TAU * 150.0 * t).sin() + 0.20 * (TAU * 450.0 * t).sin()) as f32;
    }

    let configs = [
        AmpHeadConfig::american_clean(),
        AmpHeadConfig::british_crunch(),
        AmpHeadConfig::modern_lead(),
        AmpHeadConfig::classic_bass_di(),
    ];

    for cfg in configs {
        let mut rt_head = WhiteBoxAmpHead::new(cfg, fs).expect("valid config");
        let (off_l, off_r) = rt_head
            .process_offline(&in_l, &in_r)
            .expect("offline succeeds");

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        for start in (0..total_frames).step_by(BLOCK_FRAMES) {
            let end = (start + BLOCK_FRAMES).min(total_frames);
            rt_head
                .process_block(
                    &in_l[start..end],
                    &in_r[start..end],
                    &mut rt_l[start..end],
                    &mut rt_r[start..end],
                )
                .expect("block succeeds");
        }

        let mut max_err = 0.0_f64;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
            max_err = max_err.max(f64::from((rt_l[i] - off_l[i]).abs()));
            max_err = max_err.max(f64::from((rt_r[i] - off_r[i]).abs()));
        }
        assert!(
            max_err <= 1e-6,
            "topology={:?} RT/offline max_err={max_err:.3e} > 1e-6",
            cfg.topology
        );

        let tail_len_frames = 8_000_usize;
        let tail_start = total_frames - tail_len_frames;
        let tail_len = tail_len_frames as f64;
        let dc_l: f64 = rt_l[tail_start..]
            .iter()
            .map(|&v| f64::from(v))
            .sum::<f64>()
            / tail_len;
        let dc_r: f64 = rt_r[tail_start..]
            .iter()
            .map(|&v| f64::from(v))
            .sum::<f64>()
            / tail_len;
        let dc_l_db = linear_to_db(dc_l);
        let dc_r_db = linear_to_db(dc_r);
        assert!(
            dc_l_db <= -60.0 && dc_r_db <= -60.0,
            "topology={:?} residual DC L={dc_l_db:.2} dBFS R={dc_r_db:.2} dBFS > -60 dBFS",
            cfg.topology
        );
    }
}

#[test]
fn power_supply_sag_attack_drop_and_release_recovery() {
    let fs = 48_000.0_f64;
    let sag_cfg = PowerSupplySagConfig {
        sag_amount: 0.9,
        attack_ms: 5.0,
        release_ms: 120.0,
    };
    let mut sag = PowerSupplySag::new(sag_cfg, fs).expect("valid sag config");
    let initial_rail = sag.rail_voltage();
    assert!((initial_rail - 1.0).abs() < 1e-12);

    let burst_samples = (0.025 * fs) as usize;
    let mut min_rail = 1.0_f64;
    for _ in 0..burst_samples {
        let rail = sag.step(1.5);
        min_rail = min_rail.min(rail);
    }
    assert!(
        (0.45..0.75).contains(&min_rail),
        "expected significant sag rail drop, got min_rail={min_rail:.4}"
    );

    let recovery_60ms = (0.060 * fs) as usize;
    let recovery_180ms = (0.180 * fs) as usize;
    let mut rail_at_60ms = 0.0_f64;
    let mut rail_at_180ms = 0.0_f64;
    for i in 1..=recovery_180ms {
        let rail = sag.step(0.0);
        if i == recovery_60ms {
            rail_at_60ms = rail;
        }
        if i == recovery_180ms {
            rail_at_180ms = rail;
        }
    }
    assert!(
        rail_at_60ms > min_rail + 0.05 && rail_at_180ms > rail_at_60ms && rail_at_180ms > 0.80,
        "expected smooth sag recovery in 60-180ms: min={min_rail:.4}, 60ms={rail_at_60ms:.4}, 180ms={rail_at_180ms:.4}"
    );
}

#[test]
fn tone_stack_smoothing_and_frequency_shaping() {
    let fs = 48_000.0_f64;
    let mut stack = ToneStack::new(
        ToneStackTopology::BritishJames,
        ToneStackParams {
            bass: 0.2,
            mid: 0.2,
            treble: 0.2,
            bright_cap: false,
        },
        fs,
    )
    .expect("valid tone stack");

    let mut prev = 0.0_f64;
    let mut max_jump = 0.0_f64;
    for i in 0..2_048 {
        if i == 512 {
            stack
                .set_params(ToneStackParams {
                    bass: 0.9,
                    mid: 0.9,
                    treble: 0.9,
                    bright_cap: true,
                })
                .expect("valid update");
        }
        let x = 0.25 * (TAU * 440.0 * (i as f64) / fs).sin();
        let y = stack.process_sample(x);
        if i > 0 {
            max_jump = max_jump.max((y - prev).abs());
        }
        prev = y;
    }
    assert!(
        max_jump < 0.25,
        "zipper jump detected during abrupt tone stack change: max_jump={max_jump:.4}"
    );
}

#[test]
fn all_four_topologies_differentiate_and_bass_di_keeps_sub_clean() {
    let fs = 48_000.0_f64;
    let total = 4_096;
    let mut input = vec![0.0_f32; total];
    for (i, slot) in input.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        *slot = (0.35 * (TAU * 80.0 * t).sin() + 0.30 * (TAU * 1_200.0 * t).sin()) as f32;
    }

    let configs = [
        AmpHeadConfig::american_clean(),
        AmpHeadConfig::british_crunch(),
        AmpHeadConfig::modern_lead(),
        AmpHeadConfig::classic_bass_di(),
    ];
    let mut outputs = Vec::new();
    for cfg in configs {
        let head = WhiteBoxAmpHead::new(cfg, fs).expect("valid config");
        let out = head.process_mono_offline(&input).expect("offline succeeds");
        let rms = (out[1_024..]
            .iter()
            .map(|&v| {
                let x = f64::from(v);
                x * x
            })
            .sum::<f64>()
            / ((total - 1_024) as f64))
            .sqrt();
        assert!(rms > 1e-3, "topology={:?} produced silence", cfg.topology);
        outputs.push(out);
    }

    for a in 0..outputs.len() {
        for b in (a + 1)..outputs.len() {
            let diff_rms = (outputs[a][1_024..]
                .iter()
                .zip(outputs[b][1_024..].iter())
                .map(|(&x, &y)| {
                    let d = f64::from(x - y);
                    d * d
                })
                .sum::<f64>()
                / ((total - 1_024) as f64))
                .sqrt();
            assert!(
                diff_rms > 1e-2,
                "topologies {a} and {b} outputs were too similar: diff_rms={diff_rms:.5}"
            );
        }
    }

    let bass_cfg = AmpHeadConfig::classic_bass_di();
    let bass_head = WhiteBoxAmpHead::new(bass_cfg, fs).expect("valid bass config");
    let mut sub_in = vec![0.0_f32; 4_096];
    for (i, slot) in sub_in.iter_mut().enumerate() {
        *slot = (0.3 * (TAU * 75.0 * (i as f64) / fs).sin()) as f32;
    }
    let sub_out = bass_head
        .process_mono_offline(&sub_in)
        .expect("bass sub offline succeeds");
    let sub_f64: Vec<f64> = sub_out[1_024..].iter().map(|&v| f64::from(v)).collect();
    let fund = goertzel_magnitude(&sub_f64, 75.0, fs);
    let third = goertzel_magnitude(&sub_f64, 225.0, fs);
    assert!(
        fund > third * 4.0,
        "ClassicBassDi sub path should preserve fundamental clarity: fund={fund:.5}, third={third:.5}"
    );
}

#[test]
fn fail_fast_validation_and_non_finite_input_resilience() {
    let bad_sr = WhiteBoxAmpHead::new(AmpHeadConfig::american_clean(), 0.0);
    assert!(matches!(bad_sr, Err(AmpSimError::InvalidSampleRate { .. })));

    let mut bad_cfg = AmpHeadConfig::modern_lead();
    bad_cfg.gain = f64::NAN;
    assert!(matches!(
        WhiteBoxAmpHead::new(bad_cfg, 48_000.0),
        Err(AmpSimError::NonFiniteParam { field: "gain", .. })
    ));

    let mut bad_range = AmpHeadConfig::british_crunch();
    bad_range.sag_release_ms = 500.0;
    assert!(matches!(
        WhiteBoxAmpHead::new(bad_range, 48_000.0),
        Err(AmpSimError::OutOfRangeParam {
            field: "sag_release_ms",
            ..
        })
    ));

    let mut head = WhiteBoxAmpHead::new(AmpHeadConfig::modern_lead(), 48_000.0).expect("valid");
    let in_l = [0.1_f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.2];
    let in_r = [0.1_f32, -0.1, f32::NAN, 0.2, f32::INFINITY];
    let mut out_l = [0.0_f32; 5];
    let mut out_r = [0.0_f32; 5];
    head.process_block(&in_l, &in_r, &mut out_l, &mut out_r)
        .expect("sanitizes non-finite samples");
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}
