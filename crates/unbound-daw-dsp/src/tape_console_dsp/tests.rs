use super::*;
use crate::BLOCK_FRAMES;
use assert_no_alloc::assert_no_alloc;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

fn synth_sine(sample_rate_hz: f64, freq_hz: f64, amp: f64, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let phase = 2.0 * PI * freq_hz * (n as f64) / sample_rate_hz;
        out.push((amp * phase.sin()) as f32);
    }
    out
}

fn dft_magnitude_at_freq(signal: &[f32], sample_rate_hz: f64, freq_hz: f64) -> f64 {
    let n = signal.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let mut win_sum = 0.0_f64;
    let denom = (n.saturating_sub(1)).max(1) as f64;
    for (i, &s) in signal.iter().enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
        let phase = 2.0 * PI * freq_hz * (i as f64) / sample_rate_hz;
        let x = f64::from(s) * w;
        re += x * phase.cos();
        im -= x * phase.sin();
        win_sum += w;
    }
    2.0 * (re * re + im * im).sqrt() / win_sum.max(1e-12)
}

fn measure_thd_percent(signal: &[f32], sample_rate_hz: f64, fundamental_hz: f64) -> f64 {
    let h1 = dft_magnitude_at_freq(signal, sample_rate_hz, fundamental_hz).max(1e-12);
    let mut harm_sq = 0.0_f64;
    for k in 2..=5 {
        let fk = fundamental_hz * (k as f64);
        if fk < sample_rate_hz * 0.48 {
            let hk = dft_magnitude_at_freq(signal, sample_rate_hz, fk);
            harm_sq += hk * hk;
        }
    }
    100.0 * harm_sq.sqrt() / h1
}

#[test]
fn rt_process_block_zero_allocations_under_assert_no_alloc() {
    let sr = 48_000.0;
    let mut proc = TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
        sample_rate_hz: sr,
        input_drive_db: 6.0,
        console_drive_db: 4.0,
        wow_depth: 0.25,
        flutter_depth: 0.2,
        noise_amount: 0.2,
        crosstalk_amount: 0.6,
        ..TapeConsoleDspConfig::default()
    })
    .ok()
    .unwrap();

    let mut xtalk = CrosstalkMatrixProcessor::new(sr, 8, ConsoleTopology::TubeBus);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let mut multi = [[0.0_f32; BLOCK_FRAMES]; 8];

    for i in 0..BLOCK_FRAMES {
        let t = (i as f64) / sr;
        in_l[i] = (0.4 * (2.0 * PI * 440.0 * t).sin()) as f32;
        in_r[i] = (0.35 * (2.0 * PI * 660.0 * t).sin()) as f32;
        for (ch, buf) in multi.iter_mut().enumerate() {
            buf[i] = (0.25 * (2.0 * PI * (200.0 + 100.0 * (ch as f64)) * t).sin()) as f32;
        }
    }

    assert_no_alloc(|| {
        for blk in 0..128 {
            if blk == 32 {
                proc.set_formula(TapeFormula::Formula900);
                proc.set_topology(ConsoleTopology::AmericanDiscrete);
                proc.set_input_drive_db(9.0);
            } else if blk == 64 {
                proc.set_speed(TapeSpeedIps::Ips30);
                proc.set_bias_trim_db(1.5);
                proc.set_crosstalk_amount(0.8);
            }
            let r1 = proc.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
            assert!(r1.is_ok());

            let r2 = proc.process_block_in_place(&mut out_l, &mut out_r);
            assert!(r2.is_ok());

            let [c0, c1, c2, c3, c4, c5, c6, c7] = &mut multi;
            let mut ch_refs: [&mut [f32]; 8] = [c0, c1, c2, c3, c4, c5, c6, c7];
            xtalk.process_multichannel_block(&mut ch_refs, 0.75);

            let _tele = proc.telemetry();
        }
    });

    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn rt_block_sizes_vs_offline_consistency() {
    let sr = 48_000.0;
    let total_frames = 4096;
    let in_l = synth_sine(sr, 440.0, 0.45, total_frames);
    let in_r = synth_sine(sr, 730.0, 0.35, total_frames);

    let cfg = TapeConsoleDspConfig {
        sample_rate_hz: sr,
        formula: TapeFormula::Formula456,
        speed: TapeSpeedIps::Ips15,
        topology: ConsoleTopology::AmericanDiscrete,
        input_drive_db: 6.0,
        console_drive_db: 3.0,
        wow_depth: 0.3,
        flutter_depth: 0.2,
        noise_amount: 0.25,
        crosstalk_amount: 0.5,
        dry_wet_mix: 0.85,
        ..TapeConsoleDspConfig::default()
    };

    let mut offline_proc = TapeConsoleStudioProcessor::new(cfg).ok().unwrap();
    let (off_l, off_r) = offline_proc.process_offline(&in_l, &in_r).ok().unwrap();

    for &block_size in &[32usize, 64, 128, 256, 512] {
        let mut rt_proc = TapeConsoleStudioProcessor::new(cfg).ok().unwrap();
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        for start in (0..total_frames).step_by(block_size) {
            let end = (start + block_size).min(total_frames);
            rt_proc
                .process_block(
                    &in_l[start..end],
                    &in_r[start..end],
                    &mut rt_l[start..end],
                    &mut rt_r[start..end],
                )
                .ok()
                .unwrap();
        }

        let mut max_abs_diff = 0.0_f64;
        for i in 0..total_frames {
            let dl = (f64::from(rt_l[i]) - f64::from(off_l[i])).abs();
            let dr = (f64::from(rt_r[i]) - f64::from(off_r[i])).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }
        assert!(
            max_abs_diff <= 1e-6,
            "block_size={block_size} max_abs_diff={max_abs_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn oversampler_4x_adaa_10khz_plus_12dbu_aliasing_suppression_ge_72db() {
    let sr = 48_000.0;
    let freq_hz = 10_000.0;
    let total_frames = 8192;
    let settle_frames = 2048;
    let amp_zero_vu_peak = db_to_linear(DEFAULT_CALIBRATION_REF_DBFS) * 2.0_f64.sqrt();
    let in_l = synth_sine(sr, freq_hz, amp_zero_vu_peak, total_frames);
    let in_r = in_l.clone();

    let cfg = TapeConsoleDspConfig {
        sample_rate_hz: sr,
        formula: TapeFormula::Formula456,
        speed: TapeSpeedIps::Ips30,
        topology: ConsoleTopology::AmericanDiscrete,
        input_drive_db: 12.0,
        console_drive_db: 0.0,
        wow_depth: 0.0,
        flutter_depth: 0.0,
        noise_amount: 0.0,
        crosstalk_amount: 0.0,
        dry_wet_mix: 1.0,
        ..TapeConsoleDspConfig::default()
    };

    let mut proc = TapeConsoleStudioProcessor::new(cfg).ok().unwrap();
    let (out_l, _) = proc.process_offline(&in_l, &in_r).ok().unwrap();
    let steady = &out_l[settle_frames..];

    let fund_mag = dft_magnitude_at_freq(steady, sr, freq_hz);
    assert!(fund_mag > 0.05, "fundamental too weak: {fund_mag}");

    let alias_freqs = [
        2_000.0, 4_000.0, 6_000.0, 8_000.0, 12_000.0, 14_000.0, 16_000.0, 18_000.0, 22_000.0,
    ];
    let mut worst_alias = 0.0_f64;
    let mut worst_freq = 0.0_f64;
    for &af in &alias_freqs {
        let m = dft_magnitude_at_freq(steady, sr, af);
        if m > worst_alias {
            worst_alias = m;
            worst_freq = af;
        }
    }

    let suppression_db = 20.0 * (fund_mag / worst_alias.max(1e-12)).log10();
    assert!(
        suppression_db >= 72.0,
        "10 kHz @ +12 dBu aliasing suppression={suppression_db:.2} dB < 72 dB (fund={fund_mag}, worst_alias={worst_alias} at {worst_freq} Hz)"
    );
}

#[test]
fn jiles_atherton_zero_singularity_and_hysteresis_loop() {
    for &x in &[
        0.0_f64, 1e-12, -1e-12, 5e-5, -5e-5, 9.9e-5, 1.01e-4, 25.0, -25.0,
    ] {
        let l = langevin(x);
        let dl = langevin_derivative(x);
        assert!(l.is_finite(), "langevin({x}) not finite");
        assert!(dl.is_finite(), "langevin_derivative({x}) not finite");
    }

    let boundary_below = langevin(0.999e-4);
    let boundary_above = langevin(1.001e-4);
    assert!((boundary_above - boundary_below).abs() < 1e-6);

    let mut h_pts = [0.0_f32; 64];
    let mut b_pts = [0.0_f32; 64];
    JilesAthertonSolver::sample_bh_loop(TapeFormula::Formula456, 0.0, 2.5, &mut h_pts, &mut b_pts);

    let b_up_zero = b_pts[0];
    let b_down_zero = b_pts[32];
    assert!(
        (b_up_zero - b_down_zero).abs() > 0.02,
        "expected non-zero hysteresis remanence gap, got up={b_up_zero}, down={b_down_zero}"
    );

    let mut extreme = JilesAthertonSolver::new(TapeFormula::Formula250, -3.0, 192_000.0);
    for i in 0..512 {
        let s = if i % 2 == 0 { 100.0 } else { -100.0 };
        let y = extreme.process_sample(s);
        assert!(y.is_finite() && y.abs() < 10.0);
    }
}

#[test]
fn denormal_flush_and_nan_inf_immunity() {
    let sr = 48_000.0;
    let mut proc = TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
        sample_rate_hz: sr,
        noise_amount: 0.0,
        ..TapeConsoleDspConfig::default()
    })
    .ok()
    .unwrap();

    let mut chaos_l = [0.0_f32; BLOCK_FRAMES];
    let mut chaos_r = [0.0_f32; BLOCK_FRAMES];
    chaos_l[0] = f32::NAN;
    chaos_l[1] = f32::INFINITY;
    chaos_l[2] = f32::NEG_INFINITY;
    chaos_l[3] = 1e-35_f32;
    chaos_l[4] = -1e-38_f32;
    chaos_r[0] = f32::NEG_INFINITY;
    chaos_r[1] = f32::NAN;
    chaos_r[2] = f32::INFINITY;
    chaos_r[3] = -1e-36_f32;

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    proc.process_block(&chaos_l, &chaos_r, &mut out_l, &mut out_r)
        .ok()
        .unwrap();
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));

    let silence = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..32 {
        proc.process_block(&silence, &silence, &mut out_l, &mut out_r)
            .ok()
            .unwrap();
        assert!(out_l.iter().all(|v| v.is_finite()));
        assert!(out_r.iter().all(|v| v.is_finite()));
    }
    assert!(out_l.iter().all(|&v| v == 0.0 || v.abs() >= 1e-20));
    assert!(out_r.iter().all(|&v| v == 0.0 || v.abs() >= 1e-20));

    let clean = synth_sine(sr, 1_000.0, 0.4, BLOCK_FRAMES * 8);
    let mut energy = 0.0_f64;
    for chunk in clean.as_chunks::<BLOCK_FRAMES>().0 {
        proc.process_block(chunk, chunk, &mut out_l, &mut out_r)
            .ok()
            .unwrap();
        assert!(out_l.iter().all(|v| v.is_finite()));
        for &s in &out_l {
            energy += f64::from(s) * f64::from(s);
        }
    }
    assert!(
        energy > 10.0,
        "processor failed to recover after chaos injection"
    );
}

#[test]
fn formulas_speeds_and_topologies_distinguishable_thd_and_freq_response() {
    let sr = 48_000.0;
    let total = 4096;
    let settle = 1024;
    let tone_1k = synth_sine(sr, 1_000.0, 0.5, total);

    let mut formula_thds = [0.0_f64; 4];
    for (idx, &formula) in TapeFormula::ALL.iter().enumerate() {
        let mut proc = TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
            sample_rate_hz: sr,
            formula,
            input_drive_db: 9.0,
            console_drive_db: 0.0,
            wow_depth: 0.0,
            flutter_depth: 0.0,
            noise_amount: 0.0,
            crosstalk_amount: 0.0,
            ..TapeConsoleDspConfig::default()
        })
        .ok()
        .unwrap();
        let (out_l, _) = proc.process_offline(&tone_1k, &tone_1k).ok().unwrap();
        formula_thds[idx] = measure_thd_percent(&out_l[settle..], sr, 1_000.0);
    }
    for i in 0..4 {
        for j in (i + 1)..4 {
            assert!(
                (formula_thds[i] - formula_thds[j]).abs() > 0.05,
                "formulas {i} and {j} THD too close: {:?}",
                formula_thds
            );
        }
    }

    let mut bump_55 = [0.0_f64; 3];
    let mut hf_16k = [0.0_f64; 3];
    for (idx, &speed) in TapeSpeedIps::ALL.iter().enumerate() {
        let chain = HeadBumpFilterChain::new(
            sr,
            speed,
            TapeFormula::Formula456,
            TapeEqStandard::Nab,
            3.0,
            1.0,
        );
        bump_55[idx] = chain.magnitude_db(55.0);
        hf_16k[idx] = chain.magnitude_db(16_000.0);
    }
    assert!(
        bump_55[0] > bump_55[1] && bump_55[1] > bump_55[2],
        "expected 7.5 IPS > 15 IPS > 30 IPS at 55 Hz, got {:?}",
        bump_55
    );
    assert!(
        hf_16k[2] > hf_16k[1] && hf_16k[1] > hf_16k[0],
        "expected 30 IPS > 15 IPS > 7.5 IPS at 16 kHz, got {:?}",
        hf_16k
    );

    let mut topo_h2_ratio = [0.0_f64; 3];
    let mut topo_thd = [0.0_f64; 3];
    for (idx, &topology) in ConsoleTopology::ALL.iter().enumerate() {
        let mut proc = TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
            sample_rate_hz: sr,
            formula: TapeFormula::FormulaGp9,
            topology,
            input_drive_db: -6.0,
            console_drive_db: 12.0,
            wow_depth: 0.0,
            flutter_depth: 0.0,
            noise_amount: 0.0,
            crosstalk_amount: 0.0,
            ..TapeConsoleDspConfig::default()
        })
        .ok()
        .unwrap();
        let (out_l, _) = proc.process_offline(&tone_1k, &tone_1k).ok().unwrap();
        let steady = &out_l[settle..];
        let h1 = dft_magnitude_at_freq(steady, sr, 1_000.0).max(1e-12);
        let h2 = dft_magnitude_at_freq(steady, sr, 2_000.0);
        topo_h2_ratio[idx] = h2 / h1;
        topo_thd[idx] = measure_thd_percent(steady, sr, 1_000.0);
    }
    assert!(
        topo_h2_ratio[2] > topo_h2_ratio[1] && topo_h2_ratio[1] > topo_h2_ratio[0],
        "expected TubeBus > AmericanDiscrete > BritishVca H2 ratio, got {:?}",
        topo_h2_ratio
    );
    for i in 0..3 {
        for j in (i + 1)..3 {
            assert!(
                (topo_thd[i] - topo_thd[j]).abs() > 0.05,
                "topologies {i} and {j} THD too close: {:?}",
                topo_thd
            );
        }
    }
}

#[test]
fn wow_flutter_deterministic_seed_and_crosstalk_matrix_properties() {
    let sr = 48_000.0;
    let sig = synth_sine(sr, 1_000.0, 0.4, 2048);

    let cfg_a = TapeConsoleDspConfig {
        sample_rate_hz: sr,
        seed: RenderSeed::new(12345),
        wow_depth: 0.6,
        flutter_depth: 0.5,
        noise_amount: 0.3,
        ..TapeConsoleDspConfig::default()
    };
    let mut proc_a1 = TapeConsoleStudioProcessor::new(cfg_a).ok().unwrap();
    let mut proc_a2 = TapeConsoleStudioProcessor::new(cfg_a).ok().unwrap();
    let (out_a1, _) = proc_a1.process_offline(&sig, &sig).ok().unwrap();
    let (out_a2, _) = proc_a2.process_offline(&sig, &sig).ok().unwrap();
    assert_eq!(out_a1, out_a2);

    let cfg_b = TapeConsoleDspConfig {
        seed: RenderSeed::new(67890),
        ..cfg_a
    };
    let mut proc_b = TapeConsoleStudioProcessor::new(cfg_b).ok().unwrap();
    let (out_b, _) = proc_b.process_offline(&sig, &sig).ok().unwrap();
    assert_ne!(out_a1, out_b);

    let mut xtalk = CrosstalkMatrixProcessor::new(sr, 8, ConsoleTopology::TubeBus);
    for i in 0..8 {
        assert!(xtalk.row_sum(i) < 0.15);
        for j in 0..8 {
            assert!((xtalk.weight(i, j) - xtalk.weight(j, i)).abs() < 1e-12);
        }
    }

    let low_tone = synth_sine(sr, 100.0, 0.8, 2048);
    let high_tone = synth_sine(sr, 10_000.0, 0.8, 2048);
    let mut bleed_low = 0.0_f64;
    let mut bleed_high = 0.0_f64;
    xtalk.reset();
    for &s in &low_tone {
        let (_, r) = xtalk.process_stereo_sample(f64::from(s), 0.0, 1.0);
        bleed_low += r * r;
    }
    xtalk.reset();
    for &s in &high_tone {
        let (_, r) = xtalk.process_stereo_sample(f64::from(s), 0.0, 1.0);
        bleed_high += r * r;
    }
    assert!(
        bleed_high > bleed_low * 10.0,
        "expected HF tilted crosstalk: high={bleed_high}, low={bleed_low}"
    );
}

#[test]
fn param_smoother_zipper_free_and_telemetry_frame_valid() {
    let sr = 48_000.0;
    let mut proc = TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
        sample_rate_hz: sr,
        dry_wet_mix: 0.0,
        output_trim_db: 0.0,
        noise_amount: 0.0,
        ..TapeConsoleDspConfig::default()
    })
    .ok()
    .unwrap();

    let dc = [0.4_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        proc.process_block(&dc, &dc, &mut out_l, &mut out_r)
            .ok()
            .unwrap();
    }
    let before = out_l[BLOCK_FRAMES - 1];

    proc.set_output_trim_db(-18.0);
    proc.set_dry_wet_mix(1.0);
    proc.process_block(&dc, &dc, &mut out_l, &mut out_r)
        .ok()
        .unwrap();
    let step = (f64::from(out_l[0]) - f64::from(before)).abs();
    assert!(step < 0.05, "unexpected zipper jump: {step}");

    let tone = synth_sine(
        sr,
        1_000.0,
        db_to_linear(-18.0) * 2.0_f64.sqrt(),
        BLOCK_FRAMES * 120,
    );
    for chunk in tone.as_chunks::<BLOCK_FRAMES>().0 {
        proc.process_block(chunk, chunk, &mut out_l, &mut out_r)
            .ok()
            .unwrap();
    }
    let tele = proc.telemetry();
    assert!(tele.vu_left_db.is_finite());
    assert!(tele.vu_right_db.is_finite());
    assert!(tele.bh_h_points.iter().all(|v| v.is_finite()));
    assert!(tele.bh_b_points.iter().all(|v| v.is_finite()));
    assert!(
        tele.freq_hz_points
            .iter()
            .all(|&v| v.is_finite() && v >= 20.0)
    );
    assert!(tele.freq_response_db.iter().all(|v| v.is_finite()));
    assert!(tele.sample_cursor > 0);
}

#[test]
fn config_validation_and_error_handling() {
    assert!(matches!(
        TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
            sample_rate_hz: 0.0,
            ..TapeConsoleDspConfig::default()
        }),
        Err(TapeConsoleDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        TapeConsoleStudioProcessor::new(TapeConsoleDspConfig {
            sample_rate_hz: f64::NAN,
            ..TapeConsoleDspConfig::default()
        }),
        Err(TapeConsoleDspError::InvalidSampleRate { .. })
    ));

    let mut proc = TapeConsoleStudioProcessor::new(TapeConsoleDspConfig::default())
        .ok()
        .unwrap();
    let in_l = [0.0_f32; 16];
    let in_r = [0.0_f32; 8];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];
    assert!(matches!(
        proc.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(TapeConsoleDspError::BufferLengthMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tape_console_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        for forbidden in global_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token '{forbidden}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden prod token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert_eq!(checked_files.len(), 6);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("hysteresis_ja.rs"));
    assert!(checked_files.contains("oversampler_adaa.rs"));
    assert!(checked_files.contains("head_bump_wow.rs"));
    assert!(checked_files.contains("console_transformer.rs"));
    assert!(checked_files.contains("tests.rs"));
}
